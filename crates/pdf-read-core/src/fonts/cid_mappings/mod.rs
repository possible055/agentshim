mod adobe_arabic;
mod adobe_cns1;
mod adobe_gb1;
mod adobe_japan1;
mod adobe_korea1;

#[inline]
pub fn lookup_adobe_gb1(cid: u16) -> Option<u32> {
    adobe_gb1::lookup(cid)
}

#[inline]
pub fn lookup_adobe_japan1(cid: u16) -> Option<u32> {
    adobe_japan1::lookup(cid)
}

#[inline]
pub fn lookup_adobe_cns1(cid: u16) -> Option<u32> {
    adobe_cns1::lookup(cid)
}

#[inline]
pub fn lookup_adobe_korea1(cid: u16) -> Option<u32> {
    adobe_korea1::lookup(cid)
}

#[inline]
pub fn lookup_adobe_arabic(cid: u16) -> Option<u32> {
    adobe_arabic::lookup(cid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adobe_gb1_ascii_from_cid() {
        assert_eq!(lookup_adobe_gb1(34), Some(0x41));
        assert_eq!(lookup_adobe_gb1(91), Some(0x7A));
    }

    #[test]
    fn test_adobe_japan1_ascii_from_cid() {
        assert_eq!(lookup_adobe_japan1(34), Some(0x41));
        assert_eq!(lookup_adobe_japan1(91), Some(0x7A));
    }

    #[test]
    fn test_adobe_japan1_hiragana() {
        assert_eq!(lookup_adobe_japan1(843), Some(0x3042));
    }

    #[test]
    fn test_adobe_cns1_ascii_from_cid() {
        assert_eq!(lookup_adobe_cns1(34), Some(0x41));
    }

    #[test]
    fn test_adobe_korea1_ascii_from_cid() {
        assert_eq!(lookup_adobe_korea1(34), Some(0x41));
    }

    #[test]
    fn test_adobe_korea1_hangul() {
        assert_eq!(lookup_adobe_korea1(1086), Some(0xAC00));
    }
}
