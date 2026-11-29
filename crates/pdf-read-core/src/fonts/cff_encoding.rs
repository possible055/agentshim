use std::collections::HashMap;

mod names;
mod parser;

use names::{
    glyph_name_to_sid, mac_roman_byte_to_name, sid_to_name, standard_encoding_byte_to_name,
};
pub use parser::{
    parse_cff_encoding, parse_cff_gid_mapping, parse_cff_gid_mapping_with_pdf_encoding,
};

#[cfg(test)]
mod tests;
