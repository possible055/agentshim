const MAX_SAMPLED_SKIP_ENTRIES: usize = 32;

pub const GITIGNORE_RETRY_HINT: &str =
    "Retry with include_ignored=true if the path you expect is gitignored.";

pub const UNDECODABLE_RETRY_HINT: &str =
    "Retry with fallback_encoding set to their WHATWG label to search the undecodable files.";

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub enum SkipReason {
    Binary,
    ChangedWhileSearched,
    Undecodable,
    Io,
    LineExceedsSearchHeap,
    CaptureBudget,
    Escaped,
    NonUnicodePath,
}

impl SkipReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::ChangedWhileSearched => "changed while being searched",
            Self::Undecodable => "undecodable",
            Self::Io => "io",
            Self::LineExceedsSearchHeap => "line exceeds search heap",
            Self::CaptureBudget => "matching content exceeds capture budget",
            Self::Escaped => "escaped",
            Self::NonUnicodePath => "non-unicode path",
        }
    }

    #[must_use]
    pub const fn single_file_message(self) -> &'static str {
        match self {
            Self::Binary => "single grep target is binary",
            Self::ChangedWhileSearched => "single grep target changed while being searched",
            Self::Undecodable => "single grep target is undecodable",
            Self::Io => "single grep target could not be searched",
            Self::LineExceedsSearchHeap => {
                "single grep target has a line that exceeds the search heap"
            }
            Self::CaptureBudget => "single grep target matching content exceeds the capture budget",
            Self::Escaped => "single grep target escaped the search root",
            Self::NonUnicodePath => "single grep target path is not valid Unicode",
        }
    }

    #[must_use]
    pub const fn retryable(self) -> bool {
        matches!(self, Self::ChangedWhileSearched | Self::Io)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct SkipEntry {
    pub path: String,
    pub reason: SkipReason,
}

impl SkipEntry {
    #[must_use]
    pub fn line(&self) -> String {
        format!("{} — {}", self.path, self.reason.as_str())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub struct SkipNotes {
    entries: Vec<SkipEntry>,
    total: usize,

    undecodable: bool,
}

impl SkipNotes {
    pub fn record(&mut self, path: impl Into<String>, reason: SkipReason) {
        self.total = self.total.saturating_add(1);
        self.undecodable |= reason == SkipReason::Undecodable;
        self.insert_sample(SkipEntry {
            path: path.into(),
            reason,
        });
    }

    fn insert_sample(&mut self, entry: SkipEntry) {
        let index = self.entries.partition_point(|existing| {
            (&existing.path, existing.reason.as_str()) < (&entry.path, entry.reason.as_str())
        });
        if index == MAX_SAMPLED_SKIP_ENTRIES {
            return;
        }
        if self.entries.len() == MAX_SAMPLED_SKIP_ENTRIES {
            self.entries.pop();
        }
        self.entries.insert(index, entry);
    }

    pub fn merge(&mut self, other: &Self) {
        for entry in &other.entries {
            self.insert_sample(entry.clone());
        }
        self.total = self.total.saturating_add(other.total);
        self.undecodable |= other.undecodable;
    }

    #[must_use]
    pub fn has_undecodable(&self) -> bool {
        self.undecodable
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.total
    }

    #[must_use]
    pub fn sampled(&self) -> &[SkipEntry] {
        &self.entries
    }

    #[must_use]
    pub fn terminal(&self, scan_complete: bool, noun: &str) -> Option<String> {
        if self.total == 0 {
            return None;
        }
        let shown = self.entries.len();
        let head = if scan_complete {
            format!("Skipped: {} {noun}", self.total)
        } else {
            format!("Skipped while producing this page: {} {noun}", self.total)
        };
        if shown < self.total {
            Some(format!(
                "{head}, showing {shown} — narrow path/glob to inspect the rest."
            ))
        } else {
            Some(format!("{head}."))
        }
    }
}

#[must_use]
pub fn search_tail(
    notes: &SkipNotes,
    scan_complete: bool,
    noun: &str,
    extras: impl IntoIterator<Item = String>,
    next_offset: Option<usize>,
) -> Vec<String> {
    let mut tail: Vec<String> = notes.sampled().iter().map(SkipEntry::line).collect();
    if let Some(terminal) = notes.terminal(scan_complete, noun) {
        tail.push(terminal);
    }
    tail.extend(extras);
    if let Some(next) = next_offset {
        tail.push(format!(
            "{} {}={next}.",
            super::PARTIAL_MARKER,
            super::NEXT_OFFSET_FIELD
        ));
    }
    tail
}

#[cfg(test)]
mod tests {
    use super::{SkipNotes, SkipReason, search_tail};

    #[test]
    fn terminal_reports_the_true_total_when_samples_are_capped() {
        let mut notes = SkipNotes::default();
        for index in 0..40 {
            notes.record(format!("f{index}"), SkipReason::Binary);
        }
        assert_eq!(notes.total(), 40);
        assert_eq!(notes.sampled().len(), 32);
        assert_eq!(
            notes.terminal(true, "files").as_deref(),
            Some("Skipped: 40 files, showing 32 — narrow path/glob to inspect the rest.")
        );
        let tail = search_tail(&notes, true, "files", [], Some(3));
        assert!(tail[0].ends_with(" — binary"));
        assert_eq!(
            tail.last().map(String::as_str),
            Some("Partial: next_offset=3.")
        );

        let mut later = SkipNotes::default();
        let mut earlier = SkipNotes::default();
        for index in (0..40).rev() {
            let batch = if index < 8 { &mut earlier } else { &mut later };
            batch.record(format!("f{index}"), SkipReason::Binary);
        }
        later.merge(&earlier);
        assert_eq!(search_tail(&later, true, "files", [], Some(3)), tail);
    }
}
