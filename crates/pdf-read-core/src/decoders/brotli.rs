use crate::error::{Error, Result};
use std::io::Read;

use super::StreamDecoder;

pub struct BrotliDecoder;

impl StreamDecoder for BrotliDecoder {
    fn decode(&self, input: &[u8]) -> Result<Vec<u8>> {
        let ceiling = crate::budget::stream_ceiling();
        let mut output = Vec::new();
        let mut reader = brotli::Decompressor::new(input, 4096).take(ceiling);
        reader
            .read_to_end(&mut output)
            .map_err(|e| Error::Decode(format!("BrotliDecode: {}", e)))?;
        if output.len() as u64 >= ceiling {
            return Err(Error::ResourceLimit {
                resource: "pdf_single_stream",
                scope: crate::error::LimitScope::Call,
                limit_bytes: ceiling,
                observed_bytes: output.len() as u64,
            });
        }
        crate::budget::check_stream_allocation(output.len())?;
        Ok(output)
    }

    fn name(&self) -> &str {
        "BrotliDecode"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brotli_roundtrip() {
        let original = b"Hello, PDF 2.0 BrotliDecode filter! This is a test.";

        let mut compressed = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 6, 22);
            std::io::Write::write_all(&mut writer, original).unwrap();
        }

        let decoder = BrotliDecoder;
        let decoded = decoder.decode(&compressed).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn test_brotli_empty_input() {
        let mut compressed = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 6, 22);
            std::io::Write::write_all(&mut writer, b"").unwrap();
        }
        let decoder = BrotliDecoder;
        let decoded = decoder.decode(&compressed).unwrap();
        assert!(decoded.is_empty());
    }
}
