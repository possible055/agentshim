use super::*;

#[test]
fn test_sid_to_name_notdef() {
    assert_eq!(sid_to_name(0), Some(".notdef"));
}

#[test]
fn test_sid_to_name_space() {
    assert_eq!(sid_to_name(1), Some("space"));
}

#[test]
fn test_sid_to_name_letters() {
    assert_eq!(sid_to_name(34), Some("A"));
    assert_eq!(sid_to_name(59), Some("Z"));
    assert_eq!(sid_to_name(66), Some("a"));
    assert_eq!(sid_to_name(91), Some("z"));
}

#[test]
fn test_sid_to_name_digits() {
    assert_eq!(sid_to_name(17), Some("zero"));
    assert_eq!(sid_to_name(26), Some("nine"));
}

#[test]
fn test_sid_to_name_punctuation() {
    assert_eq!(sid_to_name(2), Some("exclam"));
    assert_eq!(sid_to_name(15), Some("period"));
    assert_eq!(sid_to_name(13), Some("comma"));
}

#[test]
fn test_sid_to_name_ligatures() {
    assert_eq!(sid_to_name(109), Some("fi"));
    assert_eq!(sid_to_name(110), Some("fl"));
    assert_eq!(sid_to_name(266), Some("ff"));
    assert_eq!(sid_to_name(267), Some("ffi"));
    assert_eq!(sid_to_name(268), Some("ffl"));
}

#[test]
fn test_sid_to_name_accented() {
    assert_eq!(sid_to_name(171), Some("Aacute"));
    assert_eq!(sid_to_name(200), Some("aacute"));
    assert_eq!(sid_to_name(227), Some("ydieresis"));
}

#[test]
fn test_sid_to_name_last_entries() {
    assert_eq!(sid_to_name(388), Some("Regular"));
    assert_eq!(sid_to_name(389), Some("Roman"));
    assert_eq!(sid_to_name(390), Some("Semibold"));
}

#[test]
fn test_sid_to_name_out_of_range() {
    assert_eq!(sid_to_name(391), None);
    assert_eq!(sid_to_name(500), None);
    assert_eq!(sid_to_name(u16::MAX), None);
}

#[test]
fn test_parse_index_too_short() {
    assert_eq!(parse_index(&[0x00], 0), None);
}

#[test]
fn test_parse_index_empty() {
    let data = [0x00, 0x00];
    let result = parse_index(&data, 0);
    assert!(result.is_some());
    let (entries, next) = result.unwrap();
    assert!(entries.is_empty());
    assert_eq!(next, 2);
}

#[test]
fn test_parse_index_single_entry() {
    let data = vec![0x00, 0x01, 0x01, 0x01, 0x04, b'A', b'B', b'C'];
    let result = parse_index(&data, 0);
    assert!(result.is_some());
    let (entries, _next) = result.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0], b"ABC");
}

#[test]
fn test_parse_index_multiple_entries() {
    let data = vec![0x00, 0x02, 0x01, 0x01, 0x03, 0x05, b'H', b'i', b'O', b'K'];
    let result = parse_index(&data, 0);
    assert!(result.is_some());
    let (entries, _next) = result.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0], b"Hi");
    assert_eq!(entries[1], b"OK");
}

#[test]
fn test_parse_index_invalid_off_size_zero() {
    let data = vec![0x00, 0x01, 0x00];
    assert_eq!(parse_index(&data, 0), None);
}

#[test]
fn test_parse_index_invalid_off_size_too_large() {
    let data = vec![0x00, 0x01, 0x05];
    assert_eq!(parse_index(&data, 0), None);
}

#[test]
fn test_parse_index_truncated_offset_array() {
    let data = vec![0x00, 0x01, 0x01, 0x01];
    assert_eq!(parse_index(&data, 0), None);
}

#[test]
fn test_parse_index_with_offset() {
    let data = vec![0xFF, 0xFF, 0xFF, 0x00, 0x01, 0x01, 0x01, 0x02, b'X'];
    let result = parse_index(&data, 3);
    assert!(result.is_some());
    let (entries, _) = result.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0], b"X");
}

#[test]
fn test_parse_index_off_size_2() {
    let data = vec![0x00, 0x01, 0x02, 0x00, 0x01, 0x00, 0x03, b'A', b'B'];
    let result = parse_index(&data, 0);
    assert!(result.is_some());
    let (entries, _) = result.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0], b"AB");
}

#[test]
fn test_parse_index_data_out_of_bounds() {
    let data = vec![0x00, 0x01, 0x01, 0x01, 0xFF];
    assert_eq!(parse_index(&data, 0), None);
}

#[test]
fn test_parse_dict_operand_empty() {
    assert_eq!(parse_dict_operand(&[], 0), None);
}

#[test]
fn test_parse_dict_operand_single_byte_zero() {
    assert_eq!(parse_dict_operand(&[139], 0), Some((0, 1)));
}

#[test]
fn test_parse_dict_operand_single_byte_positive() {
    assert_eq!(parse_dict_operand(&[246], 0), Some((107, 1)));
}

#[test]
fn test_parse_dict_operand_single_byte_negative() {
    assert_eq!(parse_dict_operand(&[32], 0), Some((-107, 1)));
}

#[test]
fn test_parse_dict_operand_two_byte_positive() {
    assert_eq!(parse_dict_operand(&[247, 0], 0), Some((108, 2)));
    assert_eq!(parse_dict_operand(&[250, 255], 0), Some((1131, 2)));
}

#[test]
fn test_parse_dict_operand_two_byte_negative() {
    assert_eq!(parse_dict_operand(&[251, 0], 0), Some((-108, 2)));
    assert_eq!(parse_dict_operand(&[254, 255], 0), Some((-1131, 2)));
}

#[test]
fn test_parse_dict_operand_two_byte_truncated() {
    assert_eq!(parse_dict_operand(&[247], 0), None);
    assert_eq!(parse_dict_operand(&[251], 0), None);
}

#[test]
fn test_parse_dict_operand_three_byte_int16() {
    assert_eq!(parse_dict_operand(&[28, 0x00, 0x01], 0), Some((1, 3)));
    assert_eq!(parse_dict_operand(&[28, 0xFF, 0xFF], 0), Some((-1, 3)));
    assert_eq!(parse_dict_operand(&[28, 0x7F, 0xFF], 0), Some((32767, 3)));
}

#[test]
fn test_parse_dict_operand_three_byte_truncated() {
    assert_eq!(parse_dict_operand(&[28, 0x00], 0), None);
}

#[test]
fn test_parse_dict_operand_five_byte_int32() {
    assert_eq!(
        parse_dict_operand(&[29, 0x00, 0x00, 0x00, 0x01], 0),
        Some((1, 5))
    );
    assert_eq!(
        parse_dict_operand(&[29, 0xFF, 0xFF, 0xFF, 0xFF], 0),
        Some((-1, 5))
    );
}

#[test]
fn test_parse_dict_operand_five_byte_truncated() {
    assert_eq!(parse_dict_operand(&[29, 0x00, 0x00, 0x00], 0), None);
}

#[test]
fn test_parse_dict_operand_real_number() {
    let data = [30, 0x1A, 0x5F];
    let result = parse_dict_operand(&data, 0);
    assert!(result.is_some());
    let (val, consumed) = result.unwrap();
    assert_eq!(val, 0);
    assert_eq!(consumed, 3);
}

#[test]
fn test_parse_dict_operand_real_nibble1_end() {
    let data = [30, 0xF0];
    let result = parse_dict_operand(&data, 0);
    assert!(result.is_some());
    assert_eq!(result.unwrap(), (0, 2));
}

#[test]
fn test_parse_dict_operand_real_unterminated() {
    let data = [30, 0x12, 0x34];
    assert_eq!(parse_dict_operand(&data, 0), None);
}

#[test]
fn test_parse_dict_operand_unknown_byte() {
    assert_eq!(parse_dict_operand(&[0], 0), None);
    assert_eq!(parse_dict_operand(&[21], 0), None);
    assert_eq!(parse_dict_operand(&[255], 0), None);
}

#[test]
fn test_parse_dict_operand_with_offset() {
    let data = [0x00, 0x00, 139];
    assert_eq!(parse_dict_operand(&data, 2), Some((0, 1)));
}

#[test]
fn test_parse_top_dict_empty() {
    let (enc, charset) = parse_top_dict(&[]);
    assert_eq!(enc, 0);
    assert_eq!(charset, 0);
}

#[test]
fn test_parse_top_dict_encoding_offset() {
    let data = [181, 16];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 42);
    assert_eq!(charset, 0);
}

#[test]
fn test_parse_top_dict_charset_offset() {
    let data = [238, 15];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 0);
    assert_eq!(charset, 99);
}

#[test]
fn test_parse_top_dict_both_offsets() {
    let data = [189, 16, 239, 15];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 50);
    assert_eq!(charset, 100);
}

#[test]
fn test_parse_top_dict_two_byte_operator() {
    let data = [139, 12, 0];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 0);
    assert_eq!(charset, 0);
}

#[test]
fn test_parse_top_dict_unknown_operator() {
    let data = [181, 17];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 0);
    assert_eq!(charset, 0);
}

#[test]
fn test_parse_top_dict_skip_unparseable() {
    let data = [255, 181, 16];
    let (enc, charset) = parse_top_dict(&data);
    assert_eq!(enc, 42);
    assert_eq!(charset, 0);
}

#[test]
fn test_parse_charset_out_of_bounds() {
    assert_eq!(parse_charset(&[0x00], 5, 10), None);
}

#[test]
fn test_parse_charset_format0() {
    let data = vec![0x00, 0x00, 0x01, 0x00, 0x22, 0x00, 0x42];
    let result = parse_charset(&data, 0, 4);
    assert!(result.is_some());
    let sids = result.unwrap();
    assert_eq!(sids.len(), 4);
    assert_eq!(sids[0], 0);
    assert_eq!(sids[1], 1);
    assert_eq!(sids[2], 34);
    assert_eq!(sids[3], 66);
}

#[test]
fn test_parse_charset_format1() {
    let data = vec![0x01, 0x00, 0x22, 0x02];
    let result = parse_charset(&data, 0, 4);
    assert!(result.is_some());
    let sids = result.unwrap();
    assert_eq!(sids.len(), 4);
    assert_eq!(sids[0], 0);
    assert_eq!(sids[1], 34);
    assert_eq!(sids[2], 35);
    assert_eq!(sids[3], 36);
}

#[test]
fn test_parse_charset_format2() {
    let data = vec![0x02, 0x00, 0x42, 0x00, 0x03];
    let result = parse_charset(&data, 0, 5);
    assert!(result.is_some());
    let sids = result.unwrap();
    assert_eq!(sids.len(), 5);
    assert_eq!(sids[0], 0);
    assert_eq!(sids[1], 66);
    assert_eq!(sids[2], 67);
    assert_eq!(sids[3], 68);
    assert_eq!(sids[4], 69);
}

#[test]
fn test_parse_charset_unknown_format() {
    let data = vec![0x03];
    assert_eq!(parse_charset(&data, 0, 2), None);
}

#[test]
fn test_parse_charset_format0_truncated() {
    let data = vec![0x00, 0x00];
    let result = parse_charset(&data, 0, 3);
    assert!(result.is_some());
    let sids = result.unwrap();
    assert_eq!(sids[0], 0);
}

#[test]
fn test_parse_charset_format1_limits_to_num_glyphs() {
    let data = vec![0x01, 0x00, 0x01, 0xFF];
    let result = parse_charset(&data, 0, 3);
    assert!(result.is_some());
    let sids = result.unwrap();
    assert_eq!(sids.len(), 3);
}

#[test]
fn test_parse_encoding_table_out_of_bounds() {
    assert_eq!(parse_encoding_table(&[0x00], 5), None);
}

#[test]
fn test_parse_encoding_table_format0() {
    let data = vec![0x00, 0x03, 0x41, 0x42, 0x43];
    let result = parse_encoding_table(&data, 0);
    assert!(result.is_some());
    let map = result.unwrap();
    assert_eq!(map.get(&0x41), Some(&1));
    assert_eq!(map.get(&0x42), Some(&2));
    assert_eq!(map.get(&0x43), Some(&3));
}

#[test]
fn test_parse_encoding_table_format1() {
    let data = vec![0x01, 0x01, 0x41, 0x02];
    let result = parse_encoding_table(&data, 0);
    assert!(result.is_some());
    let map = result.unwrap();
    assert_eq!(map.get(&0x41), Some(&1));
    assert_eq!(map.get(&0x42), Some(&2));
    assert_eq!(map.get(&0x43), Some(&3));
}

#[test]
fn test_parse_encoding_table_unknown_format() {
    let data = vec![0x02];
    assert_eq!(parse_encoding_table(&data, 0), None);
}

#[test]
fn test_parse_encoding_table_format0_truncated() {
    let data = vec![0x00, 0x05, 0x41, 0x42];
    let result = parse_encoding_table(&data, 0);
    assert!(result.is_some());
    let map = result.unwrap();
    assert_eq!(map.len(), 2);
}

#[test]
fn test_parse_encoding_table_with_supplement() {
    let data = vec![0x80, 0x01, 0x41, 0x01, 0x42, 0x00, 0x22];
    let result = parse_encoding_table(&data, 0);
    assert!(result.is_some());
    let map = result.unwrap();
    assert_eq!(map.get(&0x41), Some(&1));
    assert_eq!(map.get(&0x42), Some(&34));
}

#[test]
fn test_parse_encoding_table_format1_truncated() {
    let data = vec![0x01, 0x02, 0x41, 0x01];
    let result = parse_encoding_table(&data, 0);
    assert!(result.is_some());
    let map = result.unwrap();
    assert_eq!(map.len(), 2);
}

#[test]
fn test_parse_encoding_table_format0_empty_pos() {
    let data = vec![0x00];
    assert_eq!(parse_encoding_table(&data, 0), None);
}

#[test]
fn test_parse_encoding_table_format1_empty_pos() {
    let data = vec![0x01];
    assert_eq!(parse_encoding_table(&data, 0), None);
}
