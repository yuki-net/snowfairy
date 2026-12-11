use super::*;

#[test]
fn text_edit_rejects_reversed_range_during_deserialization() {
    assert!(DocumentTextEdit::try_new(2, 1, "x").is_err());
    assert!(
        serde_json::from_str::<DocumentTextEdit>(
            r#"{"start_char":2,"end_char":1,"replacement":"x"}"#
        )
        .is_err()
    );
}

#[test]
fn transaction_requires_ordered_non_overlapping_non_empty_edits() {
    let valid = DocumentTransaction::try_new(vec![
        DocumentTextEdit::try_new(0, 1, "a").unwrap(),
        DocumentTextEdit::try_new(1, 2, "b").unwrap(),
    ])
    .unwrap();
    assert_eq!(valid.edits().len(), 2);

    assert!(DocumentTransaction::try_new(Vec::new()).is_err());
    assert!(
        DocumentTransaction::try_new(vec![DocumentTextEdit::try_new(1, 1, "").unwrap()]).is_err()
    );
    assert!(
        DocumentTransaction::try_new(vec![
            DocumentTextEdit::try_new(0, 2, "a").unwrap(),
            DocumentTextEdit::try_new(1, 3, "b").unwrap(),
        ])
        .is_err()
    );
}

#[test]
fn document_encoding_round_trips_through_domain_encoding() {
    for encoding in [
        DocumentEncoding::Utf8,
        DocumentEncoding::Utf8Bom,
        DocumentEncoding::Utf16Le,
        DocumentEncoding::Utf16Be,
    ] {
        let domain: crate::document::Encoding = encoding.into();
        assert_eq!(DocumentEncoding::from(domain), encoding);
    }
}
