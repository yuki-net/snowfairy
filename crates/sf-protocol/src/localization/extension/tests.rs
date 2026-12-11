use super::*;

fn pack(locale: &str, entries: &[(&str, &str)]) -> LocalePack {
    let manifest = serde_json::json!({
        "id": locale, "name": locale, "version": "1", "fallback": "en-US"
    });
    let document: BTreeMap<_, _> = entries.iter().copied().collect();
    LocalePack::from_json(
        &manifest.to_string(),
        &[&serde_json::to_string(&document).unwrap()],
    )
    .unwrap()
}

#[test]
fn extensions_isolate_messages_and_fallback_per_extension() {
    let mut translations = ExtensionLocalizations::default();
    translations
        .register(
            "terminal",
            None,
            [
                pack("en-US", &[("title", "Terminal"), ("close", "Close")]),
                pack("ja-JP", &[("title", "端末")]),
            ],
        )
        .unwrap();
    translations
        .register(
            "other",
            Some(LocaleId::new("fr-FR")),
            [pack("fr-FR", &[("title", "Autre")])],
        )
        .unwrap();
    let ja = LocaleId::new("ja-JP");
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("title")),
        "端末"
    );
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("close")),
        "Close"
    );
    assert_eq!(
        translations.resolve("other", &ja, &MessageId::new("title")),
        "Autre"
    );
    assert_eq!(
        translations.resolve("other", &ja, &MessageId::new("close")),
        "close"
    );
    assert_eq!(
        translations.resolve("missing", &ja, &MessageId::new("title")),
        "title"
    );
    assert!(translations.unregister("terminal"));
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("title")),
        "title"
    );
    assert_eq!(
        translations.resolve("other", &ja, &MessageId::new("title")),
        "Autre"
    );
}

#[test]
fn invalid_registration_does_not_change_existing_extensions() {
    let mut translations = ExtensionLocalizations::default();
    assert_eq!(
        translations.register("terminal", None, [pack("ja-JP", &[])]),
        Err(ExtensionLocalizationError::MissingFallback(LocaleId::new(
            "en-US"
        )))
    );
    assert_eq!(
        translations.register("terminal", None, [pack("en-US", &[]), pack("en-US", &[])]),
        Err(ExtensionLocalizationError::DuplicateLocale(LocaleId::new(
            "en-US"
        )))
    );
    translations
        .register("terminal", None, [pack("en-US", &[("title", "Terminal")])])
        .unwrap();
    assert!(matches!(
        translations.register("terminal", None, [pack("en-US", &[("title", "Other")])]),
        Err(ExtensionLocalizationError::DuplicateExtension(_))
    ));
    assert_eq!(
        translations.resolve(
            "terminal",
            &LocaleId::new("en-US"),
            &MessageId::new("title")
        ),
        "Terminal"
    );
}

#[test]
fn language_pack_contributes_and_removes_only_its_own_translations() {
    let mut translations = ExtensionLocalizations::default();
    translations
        .register(
            "terminal",
            None,
            [pack("en-US", &[("title", "Terminal"), ("close", "Close")])],
        )
        .unwrap();
    translations
        .register("other", None, [pack("en-US", &[("title", "Other")])])
        .unwrap();
    translations
        .register_translations(
            "japanese",
            [
                ("terminal".to_owned(), pack("ja-JP", &[("title", "端末")])),
                ("other".to_owned(), pack("ja-JP", &[("title", "その他")])),
            ],
        )
        .unwrap();
    let ja = LocaleId::new("ja-JP");
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("title")),
        "端末"
    );
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("close")),
        "Close"
    );
    assert!(matches!(
        translations.register_translations(
            "duplicate",
            [("terminal".to_owned(), pack("ja-JP", &[("title", "重複")]))]
        ),
        Err(ExtensionLocalizationError::DuplicateTranslation { .. })
    ));
    translations
        .register_translations(
            "french",
            [(
                "terminal".to_owned(),
                pack("fr-FR", &[("title", "Terminal FR")]),
            )],
        )
        .unwrap();
    translations.unregister_translations("japanese");
    assert_eq!(
        translations.resolve("terminal", &ja, &MessageId::new("title")),
        "Terminal"
    );
    assert_eq!(
        translations.resolve("other", &ja, &MessageId::new("title")),
        "Other"
    );
    assert_eq!(
        translations.resolve(
            "terminal",
            &LocaleId::new("fr-FR"),
            &MessageId::new("title")
        ),
        "Terminal FR"
    );
}

#[test]
fn active_locale_contract_resolves_extension_text() {
    struct Context(LocaleId);
    impl ActiveLocale for Context {
        fn active_locale(&self) -> &LocaleId {
            &self.0
        }
    }

    let mut translations = ExtensionLocalizations::default();
    translations
        .register(
            "terminal",
            None,
            [
                pack("en-US", &[("title", "Terminal"), ("close", "Close")]),
                pack("ja-JP", &[("title", "端末")]),
            ],
        )
        .unwrap();

    // アプリの現在言語は契約だけを渡し、文言は拡張が保持する。
    assert_eq!(
        translations.resolve_for(
            "terminal",
            &Context(LocaleId::new("ja-JP")),
            &MessageId::new("title")
        ),
        "端末"
    );
    // 未訳キーは拡張の既定言語へ落ちる。
    assert_eq!(
        translations.resolve_for(
            "terminal",
            &Context(LocaleId::new("ja-JP")),
            &MessageId::new("close")
        ),
        "Close"
    );
    // 未選択言語も既定言語へ落ちる。
    assert_eq!(
        translations.resolve_for(
            "terminal",
            &Context(LocaleId::new("fr-FR")),
            &MessageId::new("title")
        ),
        "Terminal"
    );
}
