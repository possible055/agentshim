use crate::error::{Error, Result};

mod ascii85;
mod ascii_hex;
mod brotli;
pub(crate) mod ccitt;
mod dct;
mod flate;
mod jbig2;
pub(crate) mod jpx;
mod lzw;
mod predictor;
mod runlength;

pub use ascii85::Ascii85Decoder;
pub use ascii_hex::AsciiHexDecoder;
pub use brotli::BrotliDecoder;
pub use ccitt::CcittFaxDecoder;
pub use dct::DctDecoder;
pub use flate::FlateDecoder;
pub use jbig2::Jbig2Decoder;
pub use lzw::LzwDecoder;
pub use predictor::{decode_predictor, CcittParams, DecodeParams, PngPredictor};
pub use runlength::RunLengthDecoder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    Flate,
    AsciiHex,
    Ascii85,
    Lzw,
    RunLength,
    Dct,
    CcittFax,
    Jbig2,
    Jpx,
    Brotli,
}

pub trait StreamDecoder {
    fn decode(&self, input: &[u8]) -> Result<Vec<u8>>;

    fn name(&self) -> &str;
}

impl Filter {
    fn parse(name: &str) -> Result<Self> {
        match name {
            "FlateDecode" | "Fl" => return Ok(Self::Flate),
            "ASCIIHexDecode" | "AHx" => return Ok(Self::AsciiHex),
            "ASCII85Decode" | "A85" => return Ok(Self::Ascii85),
            "LZWDecode" | "LZW" => return Ok(Self::Lzw),
            "RunLengthDecode" | "RL" => return Ok(Self::RunLength),
            "DCTDecode" | "DCT" => return Ok(Self::Dct),
            "CCITTFaxDecode" | "CCF" => return Ok(Self::CcittFax),
            "JBIG2Decode" => return Ok(Self::Jbig2),
            "JPXDecode" => return Ok(Self::Jpx),
            "BrotliDecode" => return Ok(Self::Brotli),
            _ => {}
        }
        match name.to_ascii_lowercase().as_str() {
            "flatedecode" => Ok(Self::Flate),
            "asciihexdecode" => Ok(Self::AsciiHex),
            "ascii85decode" => Ok(Self::Ascii85),
            "lzwdecode" => Ok(Self::Lzw),
            "runlengthdecode" => Ok(Self::RunLength),
            "dctdecode" => Ok(Self::Dct),
            "ccittfaxdecode" => Ok(Self::CcittFax),
            "jbig2decode" => Ok(Self::Jbig2),
            "jpxdecode" => Ok(Self::Jpx),
            "brotlidecode" => Ok(Self::Brotli),
            _ => Err(Error::UnsupportedFilter(name.to_owned())),
        }
    }

    fn decode(self, input: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::Flate => FlateDecoder::default().decode(input),
            Self::AsciiHex => AsciiHexDecoder.decode(input),
            Self::Ascii85 => Ascii85Decoder.decode(input),
            Self::Lzw => LzwDecoder.decode(input),
            Self::RunLength => RunLengthDecoder.decode(input),
            Self::Dct => DctDecoder.decode(input),
            Self::CcittFax => CcittFaxDecoder.decode(input),
            Self::Jbig2 => Jbig2Decoder.decode(input),
            Self::Jpx => jpx::JpxDecoder.decode(input),
            Self::Brotli => BrotliDecoder.decode(input),
        }
    }
}

pub fn decode_stream(data: &[u8], filters: &[String]) -> Result<Vec<u8>> {
    decode_stream_with_params(data, filters, None)
}

pub fn decode_stream_with_params(
    data: &[u8],
    filters: &[String],
    params: Option<&DecodeParams>,
) -> Result<Vec<u8>> {
    crate::budget::check_stream_allocation(data.len())?;
    let mut current = data.to_vec();

    for filter_name in filters {
        let filter = Filter::parse(filter_name)?;
        crate::budget::check_cancelled()?;

        current = filter.decode(&current)?;
        crate::metrics::record_decoded_stream(current.len());
        crate::budget::check_stream_allocation(current.len())?;
    }

    if let Some(params) = params {
        if params.predictor != 1 {
            current = decode_predictor(&current, params)?;
        }
    }

    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_stream_no_filters() {
        let data = b"Hello, World!";
        let result = decode_stream(data, &[]).unwrap();
        assert_eq!(result, data);
    }

    #[test]
    fn test_decode_stream_unsupported_filter() {
        let result = decode_stream(b"test", &["UnsupportedFilter".to_owned()]);
        assert!(
            matches!(result, Err(Error::UnsupportedFilter(name)) if name == "UnsupportedFilter")
        );
    }

    #[test]
    fn test_decode_stream_applies_filters_in_order() {
        let filters = ["AHx".to_owned(), "RunLengthDecode".to_owned()];
        let result = decode_stream(b"0448656C6C6F80", &filters).unwrap();
        assert_eq!(result, b"Hello");
    }

    #[test]
    fn test_filter_name_variants() {
        for (name, filter) in [
            ("A85", Filter::Ascii85),
            ("AHx", Filter::AsciiHex),
            ("ASCIIHexDecode", Filter::AsciiHex),
            ("ASCIIHEXDECODE", Filter::AsciiHex),
            ("LZW", Filter::Lzw),
            ("Fl", Filter::Flate),
            ("RL", Filter::RunLength),
            ("CCF", Filter::CcittFax),
            ("DCT", Filter::Dct),
            ("Flatedecode", Filter::Flate),
            ("FLATEDECODE", Filter::Flate),
            ("flatedecode", Filter::Flate),
            ("ascii85decode", Filter::Ascii85),
        ] {
            assert_eq!(Filter::parse(name).unwrap(), filter, "{name}");
        }
    }
}
