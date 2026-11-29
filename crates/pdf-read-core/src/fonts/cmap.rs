use crate::cache::MutexExt;
use crate::error::Result;
use regex::Regex;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct RangeEntry {
    start: u32,
    end: u32,
    target: u32,
}

#[derive(Clone, Debug)]
pub struct CMap {
    chars: HashMap<u32, String>,

    ranges: Vec<RangeEntry>,

    notdef_ranges: Vec<RangeEntry>,

    pub code_width: u8,

    pub wmode: u8,
}

impl CMap {
    pub fn get(&self, code: &u32) -> Option<std::borrow::Cow<'_, str>> {
        if let Some(s) = self.chars.get(code) {
            return Some(std::borrow::Cow::Borrowed(s));
        }

        if let Ok(pos) = self.ranges.binary_search_by(|r| {
            if r.end < *code {
                std::cmp::Ordering::Less
            } else if r.start > *code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        }) {
            let r = &self.ranges[pos];
            let cp = r.target.wrapping_add(*code - r.start);
            if let Some(ch) = char::from_u32(cp) {
                return Some(std::borrow::Cow::Owned(ch.to_string()));
            }
        }

        for range in &self.notdef_ranges {
            if range.start <= *code && *code <= range.end {
                if let Some(s) = self.chars.get(&range.target) {
                    return Some(std::borrow::Cow::Borrowed(s));
                }
            }
        }

        None
    }

    fn compress_sequential_ranges(&mut self) {
        const MIN_RUN: usize = 256;

        let notdef_targets: std::collections::HashSet<u32> =
            self.notdef_ranges.iter().map(|r| r.target).collect();

        let mut singles: Vec<(u32, u32)> = self
            .chars
            .iter()
            .filter(|(c, _)| !notdef_targets.contains(c))
            .filter_map(|(&c, s)| {
                let mut it = s.chars();
                match (it.next(), it.next()) {
                    (Some(ch), None) => Some((c, ch as u32)),
                    _ => None,
                }
            })
            .collect();
        if singles.len() < MIN_RUN {
            return;
        }
        singles.sort_unstable_by_key(|&(c, _)| c);

        let mut i = 0;
        while i < singles.len() {
            let mut j = i;
            while j + 1 < singles.len()
                && singles[j + 1].0 == singles[j].0 + 1
                && singles[j + 1].1 == singles[j].1 + 1
            {
                j += 1;
            }
            if j - i + 1 >= MIN_RUN {
                self.ranges.push(RangeEntry {
                    start: singles[i].0,
                    end: singles[j].0,
                    target: singles[i].1,
                });
                for &(c, _) in &singles[i..=j] {
                    self.chars.remove(&c);
                }
            }
            i = j + 1;
        }
        self.ranges.sort_unstable_by_key(|r| r.start);
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty() && self.ranges.is_empty() && self.notdef_ranges.is_empty()
    }

    pub fn len(&self) -> usize {
        self.chars.len() + self.ranges.len() + self.notdef_ranges.len()
    }

    fn new() -> Self {
        CMap {
            chars: HashMap::new(),
            ranges: Vec::new(),
            notdef_ranges: Vec::new(),
            code_width: 1,
            wmode: 0,
        }
    }

    fn insert(&mut self, code: u32, unicode: String) {
        self.chars.insert(code, unicode);
    }
}

#[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
pub struct CMapKey(u64);

fn compute_stream_hash(data: &[u8]) -> CMapKey {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    CMapKey(hasher.finish())
}

const MAX_CMAP_CACHE_ENTRIES: usize = 1024;

static CMAP_CACHE: std::sync::LazyLock<Mutex<crate::cache::BoundedEntryCache<CMapKey, Arc<CMap>>>> =
    std::sync::LazyLock::new(|| {
        Mutex::new(crate::cache::BoundedEntryCache::new(MAX_CMAP_CACHE_ENTRIES))
    });

pub fn clear_cmap_cache() {
    CMAP_CACHE.lock_or_recover().clear();
}

pub fn cmap_cache_size() -> usize {
    CMAP_CACHE.lock_or_recover().len()
}

#[derive(Debug, Clone)]
pub struct LazyCMap {
    raw_stream: Vec<u8>,

    cache_key: CMapKey,

    parsed: Arc<Mutex<Option<Arc<CMap>>>>,
}

impl LazyCMap {
    pub fn new(raw_stream: Vec<u8>) -> Self {
        let cache_key = compute_stream_hash(&raw_stream);
        LazyCMap {
            raw_stream,
            cache_key,
            parsed: Arc::new(Mutex::new(None)),
        }
    }

    pub fn raw_data(&self) -> &[u8] {
        &self.raw_stream
    }

    pub fn code_width(&self) -> u8 {
        self.get().map(|cmap| cmap.code_width).unwrap_or(1)
    }

    pub fn wmode(&self) -> u8 {
        self.get().map(|cmap| cmap.wmode).unwrap_or(0)
    }

    pub fn get(&self) -> Option<Arc<CMap>> {
        let mut parsed_guard = self.parsed.lock_or_recover();

        if let Some(cached) = parsed_guard.as_ref() {
            return Some(Arc::clone(cached));
        }

        {
            let mut global = CMAP_CACHE.lock_or_recover();
            if let Some(cached) = global.get(&self.cache_key) {
                let arc = Arc::clone(cached);
                *parsed_guard = Some(Arc::clone(&arc));
                log::debug!(
                    "CMap cache hit (global) for stream hash {:?}",
                    self.cache_key
                );
                return Some(arc);
            }
        }

        match parse_tounicode_cmap(&self.raw_stream) {
            Ok(cmap) => {
                let cmap_arc = Arc::new(cmap);

                *parsed_guard = Some(Arc::clone(&cmap_arc));

                {
                    let mut global = CMAP_CACHE.lock_or_recover();
                    global.insert(self.cache_key, Arc::clone(&cmap_arc));
                }

                log::debug!("CMap parsed and cached (stream hash {:?})", self.cache_key);
                Some(cmap_arc)
            }
            Err(e) => {
                log::warn!("Failed to parse lazy CMap: {}", e);
                None
            }
        }
    }
}

mod parser;

pub(crate) use parser::parse_wmode_directive_public;
pub use parser::{parse_cid_to_unicode, parse_tounicode_cmap};

#[cfg(test)]
mod tests;
