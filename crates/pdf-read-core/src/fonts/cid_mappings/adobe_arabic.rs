#![forbid(unsafe_code)]

#[inline]
pub fn lookup(cid: u16) -> Option<u32> {
    if (0x0600..=0x06FF).contains(&cid) {
        Some(cid as u32)
    } else if (0xFB50..=0xFDFF).contains(&cid) {
        Some(cid as u32)
    } else if (0xFE70..=0xFEFF).contains(&cid) {
        Some(cid as u32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_block_identity_mapping() {
        assert_eq!(lookup(0x0627), Some(0x0627));
        assert_eq!(lookup(0x0628), Some(0x0628));
        assert_eq!(lookup(0x067E), Some(0x067E));
        assert_eq!(lookup(0x0686), Some(0x0686));
        assert_eq!(lookup(0x0698), Some(0x0698));
    }

    #[test]
    fn arabic_presentation_forms_supported() {
        assert_eq!(lookup(0xFB50), Some(0xFB50));
        assert_eq!(lookup(0xFE70), Some(0xFE70));
    }

    #[test]
    fn non_arabic_returns_none() {
        assert_eq!(lookup(0x41), None);
        assert_eq!(lookup(0x01A4), None);
        assert_eq!(lookup(0x05D0), None);
    }
}
