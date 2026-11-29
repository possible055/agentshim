pub mod article_threads;
mod parser;
pub mod spatial_table_detector;
pub mod table_extractor;
pub mod traversal;
pub mod types;

pub use article_threads::{parse_article_threads, ArticleThread, Bead};
pub use parser::{parse_structure_tree, parse_structure_tree_with_budget};
pub use spatial_table_detector::{
    detect_tables_from_spans, DetectedTable, SpatialTableDetector, TableDetectionConfig,
};
pub use table_extractor::{
    extract_table, extract_table_from_spans, find_table_elements, find_table_elements_all_pages,
    Table, TableCell, TableRow,
};
pub use traversal::{
    extract_reading_order, traverse_structure_tree, traverse_structure_tree_all_pages, ListRole,
    OrderedContent,
};
pub use types::{
    ActualTextIndex, MarkInfo, McidScope, ParentTree, StructChild, StructElem, StructTreeRoot,
    StructType,
};
