use crate::encryption::EncryptionHandler;
use crate::error::{Error, Result};
use crate::layout::TextSpan;
use crate::object::{Object, ObjectRef};
use crate::parser::parse_object;
use crate::parser_config::ParserOptions;
use crate::pipeline::{
    converters::OutputConverter, MarkdownOutputConverter, ReadingOrderContext, TextPipeline,
    TextPipelineConfig,
};
use crate::structure::traverse_structure_tree;
use crate::xref::{find_xref_offset, parse_xref, CrossRefTable};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

mod actualtext;
mod annotations_and_permissions;
mod assessment;
mod bidi_and_scripts;
mod block_ordering;
mod classification;
mod column_detection;
mod column_ordering;
mod embedded_font_widths;
mod font_identity;
mod font_loading;
mod image_and_font_public;
mod image_handles;
mod markdown;
mod object_loading;
mod object_streams_and_catalog;
mod opening_and_encryption;
mod page_content_api;
mod page_tree;
mod parsing;
mod preflight;
mod raw_spans;
mod region_extraction;
#[cfg(feature = "rendering")]
mod rendering;
mod rowspan_and_decryption;
mod sidebar_ordering;
mod span_extraction;
mod span_postprocessing;
mod span_spacing;
mod structure_and_pages;
mod structure_ordering;
mod tables_images_embedded;
mod text_assembly;
mod text_entry;
mod text_normalization;
mod vector_extraction;
mod warnings_and_gutters;
mod widget_spans;
mod word_and_line_extraction;

pub use parsing::{parse_header, parse_trailer, ExtractedImageRef, ImageFormat};
pub(crate) use preflight::ActualTextAction;

pub use assessment::{PageTextAssessment, PageTextStatus, PageVisualAssessment};

pub(crate) use crate::cache::MutexExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadingOrder {
    #[default]
    TopToBottom,

    ColumnAware,

    Structure,
}

enum PdfReader {
    File(BufReader<File>),
    Memory(BufReader<Cursor<Vec<u8>>>),
}

impl Read for PdfReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            PdfReader::File(r) => r.read(buf),
            PdfReader::Memory(r) => r.read(buf),
        }
    }
}

impl Seek for PdfReader {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        match self {
            PdfReader::File(r) => r.seek(pos),
            PdfReader::Memory(r) => r.seek(pos),
        }
    }
}

impl BufRead for PdfReader {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        match self {
            PdfReader::File(r) => r.fill_buf(),
            PdfReader::Memory(r) => r.fill_buf(),
        }
    }

    fn consume(&mut self, amt: usize) {
        match self {
            PdfReader::File(r) => r.consume(amt),
            PdfReader::Memory(r) => r.consume(amt),
        }
    }
}

const MAX_RECURSION_DEPTH: u32 = 100;
const MAX_GUTTER_SCAN_WIDTH: f32 = 100_000.0;

#[cfg(feature = "rendering")]
#[derive(Debug, Clone)]
pub struct PageInfo {
    pub media_box: crate::geometry::Rect,

    pub crop_box: Option<crate::geometry::Rect>,

    pub rotation: i32,
}

const DEFAULT_OBJECT_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

const DEFAULT_XOBJECT_CACHE_MAX_ENTRIES: usize = 1024;

const DEFAULT_STREAM_CACHE_BYTES: usize = 50 * 1024 * 1024;

pub(crate) fn admit_xobject_stream(
    document: &PdfDocument,
    xobject_ref: crate::object::ObjectRef,
    data: &[u8],
) {
    let room = crate::budget::stream_cache_room().min(DEFAULT_STREAM_CACHE_BYTES);
    let current = document.xobject_stream_cache_bytes.load(Ordering::Relaxed);
    let proposed = current.saturating_add(data.len());
    if data.len() > room || proposed > DEFAULT_STREAM_CACHE_BYTES {
        return;
    }
    if crate::budget::check_stream_cache_growth(proposed).is_err() {
        return;
    }
    document
        .xobject_stream_cache_bytes
        .store(proposed, Ordering::Relaxed);
    document
        .xobject_stream_cache
        .lock_or_recover()
        .insert(xobject_ref, std::sync::Arc::new(data.to_vec()));
}

const FORWARD_GAP_K: f32 = 1.25;

const SAME_LINE_REORDER_MAX_GAP_FACTOR: f32 = 3.0;

pub(crate) use crate::cache::BoundedEntryCache;

struct BoundedObjectCache {
    map: HashMap<ObjectRef, Object>,
    insertion_order: std::collections::VecDeque<ObjectRef>,
    current_bytes: usize,
    max_bytes: usize,
}

impl BoundedObjectCache {
    fn new(max_bytes: usize) -> Self {
        Self {
            map: HashMap::new(),
            insertion_order: std::collections::VecDeque::new(),
            current_bytes: 0,
            max_bytes,
        }
    }

    fn get(&self, key: &ObjectRef) -> Option<&Object> {
        self.map.get(key)
    }

    fn insert(&mut self, key: ObjectRef, value: Object) {
        let entry_size = Self::estimate_size(&value);

        if entry_size > self.max_bytes {
            return;
        }

        if let Some(old_val) = self.map.get(&key) {
            self.current_bytes = self
                .current_bytes
                .saturating_sub(Self::estimate_size(old_val));
        }

        let mut skipped_self = false;
        while self.current_bytes + entry_size > self.max_bytes {
            match self.insertion_order.pop_front() {
                Some(old_key) => {
                    if old_key == key {
                        if skipped_self {
                            self.insertion_order.push_front(old_key);
                            break;
                        }
                        self.insertion_order.push_back(old_key);
                        skipped_self = true;
                        continue;
                    }
                    if let Some(old_val) = self.map.remove(&old_key) {
                        self.current_bytes = self
                            .current_bytes
                            .saturating_sub(Self::estimate_size(&old_val));
                    }
                }
                None => break,
            }
        }

        if self.map.insert(key, value).is_none() {
            self.insertion_order.push_back(key);
        }
        self.current_bytes += entry_size;
        crate::metrics::record_object_cache(self.current_bytes);
        if crate::budget::check_cache_growth(self.current_bytes, self.map.len()).is_err() {
            self.evict_to(
                crate::budget::active_limits()
                    .map_or(self.max_bytes, |limits| limits.object_cache_bytes),
            );
        }
    }

    fn evict_to(&mut self, target: usize) {
        while self.current_bytes > target {
            let Some(key) = self.insertion_order.pop_front() else {
                break;
            };
            if let Some(value) = self.map.remove(&key) {
                self.current_bytes = self
                    .current_bytes
                    .saturating_sub(Self::estimate_size(&value));
            }
        }
    }

    fn len(&self) -> usize {
        self.map.len()
    }

    fn keys(&self) -> impl Iterator<Item = &ObjectRef> {
        self.map.keys()
    }

    fn clear(&mut self) {
        self.map.clear();
        self.insertion_order.clear();
        self.current_bytes = 0;
    }

    fn estimate_size(obj: &Object) -> usize {
        Self::estimate_size_depth(obj, 8)
    }

    fn estimate_size_depth(obj: &Object, depth: u8) -> usize {
        if depth == 0 {
            return 64;
        }
        match obj {
            Object::Stream { dict, data } => {
                let dict_size: usize = dict
                    .iter()
                    .map(|(k, v)| k.len() + 32 + Self::estimate_size_depth(v, depth - 1))
                    .sum();
                data.len() + dict_size + 64
            }
            Object::Dictionary(d) => {
                let inner: usize = d
                    .iter()
                    .map(|(k, v)| k.len() + 32 + Self::estimate_size_depth(v, depth - 1))
                    .sum();
                inner + 64
            }
            Object::Array(a) => {
                let inner: usize = a
                    .iter()
                    .map(|v| Self::estimate_size_depth(v, depth - 1))
                    .sum();
                inner + 64
            }
            Object::String(s) => s.len() + 32,
            Object::Name(s) => s.len() + 32,
            _ => 32,
        }
    }
}

thread_local! {
    static RESOLVING_STACK: RefCell<HashSet<ObjectRef>> = RefCell::new(HashSet::new());
    static RECURSION_DEPTH: RefCell<u32> = const { RefCell::new(0) };
}

pub struct PdfDocument {
    reader: Mutex<PdfReader>,

    load_lock: Mutex<()>,

    version: (u8, u8),

    xref: CrossRefTable,

    trailer: Object,

    object_cache: Mutex<BoundedObjectCache>,

    encryption_handler: Mutex<Option<EncryptionHandler>>,

    encrypt_dict_ref: Mutex<Option<ObjectRef>>,

    #[allow(dead_code)]
    options: ParserOptions,

    #[allow(dead_code)]
    header_offset: u64,

    font_cache: Mutex<BoundedEntryCache<ObjectRef, Arc<crate::fonts::FontInfo>>>,

    font_set_cache: Mutex<BoundedEntryCache<ObjectRef, Vec<(String, Arc<crate::fonts::FontInfo>)>>>,

    font_fingerprint_cache:
        Mutex<BoundedEntryCache<u64, Vec<(String, Arc<crate::fonts::FontInfo>)>>>,

    font_name_set_cache:
        Mutex<BoundedEntryCache<u64, (Arc<Vec<(String, Arc<crate::fonts::FontInfo>)>>, u64)>>,

    font_identity_cache: Mutex<BoundedEntryCache<u64, Arc<crate::fonts::FontInfo>>>,

    font_id_hash_cache: Mutex<HashMap<ObjectRef, u64>>,

    structure_tree_cache: Mutex<Option<Option<Arc<crate::structure::StructTreeRoot>>>>,

    structure_content_cache: Mutex<Option<HashMap<u32, Vec<crate::structure::OrderedContent>>>>,

    actualtext_index_cache: Mutex<Option<Option<Arc<crate::structure::ActualTextIndex>>>>,

    pub(crate) mc_actualtext_mcids: Mutex<HashMap<usize, HashSet<u32>>>,

    table_elements_cache: Mutex<Option<HashMap<u32, Vec<crate::structure::StructElem>>>>,

    page_cache: Mutex<HashMap<usize, Object>>,

    page_cache_populated: AtomicBool,

    scanned_object_offsets: Mutex<Option<HashMap<u32, u64>>>,

    objstm_recovery_done: Mutex<bool>,

    image_xobject_cache: Mutex<HashSet<ObjectRef>>,

    pub(crate) xobject_text_free_cache: Mutex<HashSet<ObjectRef>>,

    pub(crate) xobject_stream_cache: Mutex<HashMap<ObjectRef, std::sync::Arc<Vec<u8>>>>,
    pub(crate) xobject_stream_cache_bytes: AtomicUsize,

    pub(crate) xobject_spans_cache:
        Mutex<BoundedEntryCache<(ObjectRef, [i64; 6]), Option<Vec<crate::layout::TextSpan>>>>,

    pub(crate) form_xobject_images_cache:
        Mutex<BoundedEntryCache<ObjectRef, Vec<crate::extractors::PdfImage>>>,

    page_content_cache: Mutex<BoundedEntryCache<usize, std::sync::Arc<Vec<u8>>>>,

    page_spans_cache: Mutex<BoundedEntryCache<usize, std::sync::Arc<Vec<crate::layout::TextSpan>>>>,

    page_chars_cache: Mutex<BoundedEntryCache<usize, std::sync::Arc<Vec<crate::layout::TextChar>>>>,

    running_artifact_signatures:
        Mutex<Option<std::sync::Arc<std::collections::HashMap<String, usize>>>>,

    article_threads_cache: Mutex<Option<std::sync::Arc<Vec<crate::structure::ArticleThread>>>>,

    output_intent_cmyk_profile_cache:
        Mutex<Option<Option<std::sync::Arc<crate::color::IccProfile>>>>,

    accumulated_warnings: Mutex<Vec<String>>,

    warning_sink: std::sync::Arc<crate::extractors::warnings::WarningSink>,
}

const _: () = {
    fn _assert_send_sync<T: Send + Sync>() {}
    fn _check() {
        _assert_send_sync::<PdfDocument>();
    }
};

impl std::fmt::Debug for PdfDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfDocument")
            .field("version", &self.version)
            .field("xref_entries", &self.xref.len())
            .field("cached_objects", &self.object_cache.lock_or_recover().len())
            .finish_non_exhaustive()
    }
}

struct ImageExtractFilter {
    min_width: i64,

    min_height: i64,

    max_pixels: u64,

    skip_indexed_small: i64,
}

impl Default for ImageExtractFilter {
    fn default() -> Self {
        Self {
            min_width: 8,
            min_height: 8,
            max_pixels: u64::MAX,
            skip_indexed_small: 0,
        }
    }
}

const DEFAULT_MAX_IMAGE_PIXELS: u64 = 16_000_000;

impl ImageExtractFilter {
    fn markdown(max_pixels_override: Option<u64>) -> Self {
        Self {
            min_width: 32,
            min_height: 32,
            max_pixels: max_pixels_override.unwrap_or(DEFAULT_MAX_IMAGE_PIXELS),
            skip_indexed_small: 64,
        }
    }
}
