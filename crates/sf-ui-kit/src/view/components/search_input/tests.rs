use super::*;
#[test]
fn utf16_indices_do_not_split_multibyte_search_text() {
    let text = "a枝🌿b";
    assert_eq!(byte_index(text, 2), 4);
    assert_eq!(byte_index(text, 3), 4);
    assert_eq!(byte_index(text, 4), 8);
    assert_eq!(utf16_index(text, 8), 4);
}
