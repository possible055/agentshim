#[cfg(feature = "jpeg2000")]
use crate::error::Error;
use crate::error::Result;

pub struct JpxDecoder;

impl super::StreamDecoder for JpxDecoder {
    fn decode(&self, input: &[u8]) -> Result<Vec<u8>> {
        Ok(input.to_vec())
    }

    fn name(&self) -> &str {
        "JPXDecode"
    }
}

#[cfg(feature = "jpeg2000")]
pub struct JpxImage {
    pub samples: Vec<u8>,
    pub num_components: u8,
}

#[cfg(feature = "jpeg2000")]
pub fn decode_jpx(bytes: &[u8]) -> Result<JpxImage> {
    use hayro_jpeg2000::{DecodeSettings, Image};

    let image = Image::new(bytes, &DecodeSettings::default()).map_err(|e| {
        Error::UnsupportedFilter(format!("JPXDecode: JPEG 2000 decode failed: {e:?}"))
    })?;

    let pixel_count = image.width() as usize * image.height() as usize;
    if pixel_count == 0 {
        return Err(Error::UnsupportedFilter(
            "JPXDecode: JPEG 2000 image has no pixels".to_string(),
        ));
    }
    let samples = image.decode().map_err(|e| {
        Error::UnsupportedFilter(format!("JPXDecode: JPEG 2000 decode failed: {e:?}"))
    })?;
    if samples.is_empty() || !samples.len().is_multiple_of(pixel_count) {
        return Err(Error::UnsupportedFilter(
            "JPXDecode: decoded sample count does not match image dimensions".to_string(),
        ));
    }
    let num_components = samples.len() / pixel_count;
    let num_components = u8::try_from(num_components).map_err(|_| {
        Error::UnsupportedFilter("JPXDecode: too many image components".to_string())
    })?;
    Ok(JpxImage {
        samples,
        num_components,
    })
}
