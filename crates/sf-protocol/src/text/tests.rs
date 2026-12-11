use super::*;

#[test]
fn transaction_and_undo_redo_preserve_unicode() {
    let mut buffer = TextBuffer::from_string("a日本😀z".to_owned());
    assert!(buffer.replace_char_range(1..4, "🦀").unwrap());
    assert_eq!(buffer.to_contiguous_string(), "a🦀z");
    assert!(buffer.undo());
    assert_eq!(buffer.to_contiguous_string(), "a日本😀z");
    assert!(buffer.redo());
    assert_eq!(buffer.to_contiguous_string(), "a🦀z");
}

#[test]
fn crlf_detection_uses_rope_without_concatenating() {
    assert!(!TextBuffer::from_string("a\nb".into()).contains_crlf());
    assert!(!TextBuffer::from_string("a\rb".into()).contains_crlf());
    assert!(TextBuffer::from_string("a".repeat(4096) + "\r\nb").contains_crlf());
    assert!(TextBuffer::from_string("a\nb\r\n".into()).contains_crlf());
}

#[test]
fn utf16_positions_reject_surrogate_middle() {
    let buffer = TextBuffer::from_string("日本😀\r\nnext".to_owned());
    let emoji_end = buffer.position_to_char(Position::new(0, 4)).unwrap();
    assert_eq!(
        buffer.char_to_position(emoji_end).unwrap(),
        Position::new(0, 4)
    );
    assert!(buffer.position_to_char(Position::new(0, 3)).is_err());
    assert_eq!(buffer.position_to_char(Position::new(1, 4)).unwrap(), 9);
}

#[test]
fn byte_ranges_must_be_utf8_boundaries() {
    let mut buffer = TextBuffer::from_string("a😀b".to_owned());
    assert!(buffer.replace_byte_range(1..5, "x").unwrap());
    assert_eq!(buffer.to_contiguous_string(), "axb");

    let buffer = TextBuffer::from_string("a😀b".to_owned());
    assert!(buffer.byte_to_char(2).is_err());
}

#[test]
fn multiple_non_overlapping_edits_form_one_undo_step() {
    let mut buffer = TextBuffer::from_string("abcdef".to_owned());
    buffer
        .apply_transaction(vec![TextEdit::new(1..2, "XX"), TextEdit::new(4..5, "Y")])
        .unwrap();
    assert_eq!(buffer.to_contiguous_string(), "aXXcdYf");
    assert!(buffer.undo());
    assert_eq!(buffer.to_contiguous_string(), "abcdef");
    assert!(buffer.redo());
    assert_eq!(buffer.to_contiguous_string(), "aXXcdYf");
}

#[test]
fn search_returns_character_ranges() {
    let buffer = TextBuffer::from_string("日本語 日本語".to_owned());
    assert_eq!(buffer.find("日本", true), vec![0..2, 4..6]);

    let buffer = TextBuffer::from_string("Straße STRASSE".to_owned());
    assert_eq!(buffer.find("straße", false), vec![0..6]);
}

#[test]
fn large_document_middle_edits_stay_on_rope_operations() {
    let content = "0123456789日本😀\n".repeat(300_000);
    let mut buffer = TextBuffer::from_string(content);
    let original_len = buffer.len_chars();
    for _ in 0..200 {
        let middle = buffer.len_chars() / 2;
        buffer.replace_char_range(middle..middle, "x").unwrap();
    }
    assert_eq!(buffer.len_chars(), original_len + 200);
    for _ in 0..200 {
        assert!(buffer.undo());
    }
    assert_eq!(buffer.len_chars(), original_len);
}
