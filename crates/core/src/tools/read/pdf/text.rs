use agentshim_pdf_read::{MarkdownOptions, PageTextStatus, PdfReadDocument};
use tokio_util::sync::CancellationToken;

use crate::tools::ToolOutput;

use super::{
    PdfContinuation, PdfMode, PdfPageOutcome, PdfPageState, PdfReadOutcome, PdfRetryRequest,
    ReadError, ReadRequest, check_pdf_cancellation, format::format_pdf_outcome,
};

pub struct TextRead<'a> {
    pub absolute: &'a str,
    pub mode: PdfMode,
    pub page_count: usize,
    pub source_id: &'a str,
}

pub fn read_pdf_text(
    document: &PdfReadDocument,
    read: &TextRead<'_>,
    pages: Vec<usize>,
    request: &ReadRequest,
    cancellation: &CancellationToken,
    output_budget: &dyn crate::output::CallBudget,
) -> Result<ToolOutput, ReadError> {
    let TextRead {
        absolute,
        mode,
        page_count,
        source_id,
    } = *read;
    if let Some(offset) = request
        .decoded_pdf_cursor()?
        .and_then(|cursor| cursor.text_offset)
    {
        return resume_page(
            document,
            read,
            pages[0],
            offset,
            cancellation,
            output_budget,
        );
    }

    let selected_first = pages[0];
    let selected_last = pages[pages.len() - 1];
    let mut committed: Vec<PdfPageOutcome> = Vec::new();
    let mut stopped_before = None;

    let mut has_text = false;
    for page in pages {
        check_pdf_cancellation(cancellation)?;
        let mut outcome = extract_page(document, page);
        if let Some(error) = outcome.fatal.take() {
            return Err(error);
        }
        has_text |= matches!(
            outcome.state,
            PdfPageState::TextReady | PdfPageState::TextUncertain
        );
        let mut candidate = committed.clone();
        candidate.push(outcome);
        if fits(
            absolute,
            mode,
            page_count,
            source_id,
            &candidate,
            None,
            cancellation,
            output_budget,
        ) {
            committed = candidate;
            document.release_page_scratch();
            check_pdf_cancellation(cancellation)?;
            continue;
        }
        stopped_before = Some(page);
        break;
    }

    if committed.is_empty() {
        let page = stopped_before.unwrap_or(selected_first);
        return resume_page(document, read, page, 0, cancellation, output_budget);
    }

    if !has_text && stopped_before.is_none() {
        let states: Vec<PdfPageState> = committed.iter().map(|page| page.state).collect();
        if states
            .iter()
            .all(|state| *state == PdfPageState::Unavailable)
        {
            return Err(ReadError::PdfProcessing(format!(
                "no page in {} could be processed",
                page_range_label(selected_first, selected_last)
            )));
        }
        if states.contains(&PdfPageState::ImageRequired)
            && states
                .iter()
                .all(|state| matches!(state, PdfPageState::ImageRequired | PdfPageState::Blank))
        {
            return Err(ReadError::PdfImageRequired {
                pages: page_range_label(selected_first, selected_last),
                cursor: crate::tools::read::cursor::encode(source_id, None),
            });
        }
    }

    let outcome = build_text_outcome(mode, page_count, source_id, &committed, None);
    Ok(ToolOutput::new(format_pdf_outcome(absolute, &outcome)))
}

fn extract_page(document: &PdfReadDocument, page: usize) -> PdfPageOutcome {
    let markdown = match document
        .page_to_markdown(page, &MarkdownOptions::default())
        .map_err(ReadError::from)
    {
        Ok(markdown) => markdown,
        Err(error) if is_fatal(&error) => {
            return PdfPageOutcome {
                index: page,
                state: PdfPageState::Unavailable,
                body: String::new(),
                fatal: Some(error),
            };
        }
        Err(error) => return unavailable_page(page, &error),
    };

    let trimmed = markdown.trim();
    if !trimmed.is_empty() {
        let uncertain = document
            .assess_page_text(page)
            .is_ok_and(|text| text.status == PageTextStatus::Uncertain);
        let state = if uncertain {
            PdfPageState::TextUncertain
        } else {
            PdfPageState::TextReady
        };
        return PdfPageOutcome {
            index: page,
            state,
            body: trimmed.to_owned(),
            fatal: None,
        };
    }

    match document.assess_page_visual(page).map_err(ReadError::from) {
        Ok(visual) if visual.has_visible_content() => PdfPageOutcome {
            index: page,
            state: PdfPageState::ImageRequired,
            body: format!(
                "(no extractable text; retry with pdf_mode=\"image\" and pages=\"{}\")",
                page + 1
            ),
            fatal: None,
        },
        Ok(_) => PdfPageOutcome {
            index: page,
            state: PdfPageState::Blank,
            body: "(blank page)".to_owned(),
            fatal: None,
        },
        Err(error) if is_fatal(&error) => PdfPageOutcome {
            index: page,
            state: PdfPageState::Unavailable,
            body: String::new(),
            fatal: Some(error),
        },
        Err(error) => unavailable_page(page, &error),
    }
}

fn unavailable_page(page: usize, error: &ReadError) -> PdfPageOutcome {
    PdfPageOutcome {
        index: page,
        state: PdfPageState::Unavailable,
        body: format!("(page could not be processed: {error})"),
        fatal: None,
    }
}

fn is_fatal(error: &ReadError) -> bool {
    match error {
        ReadError::Cancelled | ReadError::ResourceLimit { .. } => true,
        ReadError::Pdf(inner) => match inner.kind() {
            agentshim_pdf_read::PdfReadErrorKind::ResourceLimit => !matches!(
                inner.limit().map(|limit| limit.scope),
                Some(agentshim_pdf_read::LimitScope::Page)
            ),
            agentshim_pdf_read::PdfReadErrorKind::Cancelled
            | agentshim_pdf_read::PdfReadErrorKind::Encrypted => true,
            _ => false,
        },
        _ => false,
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "the candidate envelope mirrors every continuation field that affects its cost"
)]
fn fits(
    absolute: &str,
    mode: PdfMode,
    page_count: usize,
    source_id: &str,
    pages: &[PdfPageOutcome],
    first_body: Option<&str>,
    cancellation: &CancellationToken,
    output_budget: &dyn crate::output::CallBudget,
) -> bool {
    let outcome = build_text_outcome(mode, page_count, source_id, pages, first_body);
    let output = ToolOutput::new(format_pdf_outcome(absolute, &outcome));
    output.fits_content_and_call(output_budget, cancellation)
}

fn resume_page(
    document: &PdfReadDocument,
    read: &TextRead<'_>,
    page: usize,
    offset: usize,
    cancellation: &CancellationToken,
    output_budget: &dyn crate::output::CallBudget,
) -> Result<ToolOutput, ReadError> {
    let TextRead {
        absolute,
        mode,
        page_count,
        source_id,
    } = *read;
    let budget = output_budget.page_bytes();
    let chunk =
        document.page_to_markdown_chunk(page, &MarkdownOptions::default(), offset, budget)?;
    if chunk.text.is_empty() && offset >= chunk.page_bytes && chunk.page_bytes > 0 {
        let outcome = completed_page_outcome(mode, page_count, source_id, page);
        return Ok(ToolOutput::new(format_pdf_outcome(absolute, &outcome)));
    }

    let mut low = 0_usize;
    let mut high = chunk.text.len();
    let mut best = 0_usize;
    while low <= high {
        let midpoint = low + (high - low) / 2;
        let end = chunk.text.floor_char_boundary(midpoint);
        let candidate = page_chunk_outcome(
            mode,
            page_count,
            source_id,
            page,
            &chunk.text[..end],
            (offset + end < chunk.page_bytes).then_some(offset + end),
        );
        let output = ToolOutput::new(format_pdf_outcome(absolute, &candidate));
        if output.fits_content_and_call(output_budget, cancellation) {
            best = end;
            if midpoint == high {
                break;
            }
            low = midpoint + 1;
        } else {
            if midpoint == 0 {
                break;
            }
            high = midpoint - 1;
        }
    }
    if best == 0 {
        return Err(crate::output::OutputError::BurstLimit.into());
    }

    let outcome = page_chunk_outcome(
        mode,
        page_count,
        source_id,
        page,
        &chunk.text[..best],
        (offset + best < chunk.page_bytes).then_some(offset + best),
    );
    Ok(ToolOutput::new(format_pdf_outcome(absolute, &outcome)))
}

fn page_chunk_outcome(
    mode: PdfMode,
    page_count: usize,
    source_id: &str,
    page: usize,
    body: &str,
    next_offset: Option<usize>,
) -> PdfReadOutcome {
    PdfReadOutcome {
        mode,
        page_count,
        source_id: source_id.to_owned(),
        pages: vec![PdfPageOutcome {
            index: page,
            state: PdfPageState::TextReady,
            body: body.to_owned(),
            fatal: None,
        }],
        continuation: next_offset.map(|offset| PdfContinuation {
            pages: page_range_label(page, page),
            text_offset: Some(offset),
        }),
        retry_with: Vec::new(),
    }
}

fn completed_page_outcome(
    mode: PdfMode,
    page_count: usize,
    source_id: &str,
    page: usize,
) -> PdfReadOutcome {
    PdfReadOutcome {
        mode,
        page_count,
        source_id: source_id.to_owned(),
        pages: vec![PdfPageOutcome {
            index: page,
            state: PdfPageState::TextReady,
            body: "No remaining text at this offset.".to_owned(),
            fatal: None,
        }],
        continuation: None,
        retry_with: Vec::new(),
    }
}

pub fn page_range_label(first: usize, last: usize) -> String {
    if first == last {
        format!("{}", first + 1)
    } else {
        format!("{}-{}", first + 1, last + 1)
    }
}

fn build_text_outcome(
    mode: PdfMode,
    page_count: usize,
    source_id: &str,
    pages: &[PdfPageOutcome],
    first_body: Option<&str>,
) -> PdfReadOutcome {
    let last = pages[pages.len() - 1].index;
    let delivered = pages
        .iter()
        .enumerate()
        .map(|(position, page)| PdfPageOutcome {
            index: page.index,
            state: page.state,
            body: match (position, first_body) {
                (0, Some(body)) => body.to_owned(),
                _ => page.body.clone(),
            },
            fatal: None,
        })
        .collect::<Vec<_>>();

    let truncated_first_page = first_body.is_some();
    let continuation = if truncated_first_page {
        Some(PdfContinuation {
            pages: page_range_label(last, last),
            text_offset: None,
        })
    } else if last + 1 < page_count {
        let next_first = last + 1;
        let next_last = (next_first + delivered.len() - 1).min(page_count - 1);
        Some(PdfContinuation {
            pages: page_range_label(next_first, next_last),
            text_offset: None,
        })
    } else {
        None
    };

    let retry_with = delivered
        .iter()
        .filter(|page| page.state == PdfPageState::ImageRequired)
        .map(|page| PdfRetryRequest {
            mode: PdfMode::Image,
            pages: page_range_label(page.index, page.index),
        })
        .collect();

    PdfReadOutcome {
        mode,
        page_count,
        source_id: source_id.to_owned(),
        pages: delivered,
        continuation,
        retry_with,
    }
}
