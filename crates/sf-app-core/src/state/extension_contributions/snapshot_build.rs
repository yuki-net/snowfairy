use super::*;

pub(super) fn build_snapshot(
    extensions: Vec<HostExtension>,
    contributions: Vec<HostExtensionContributions>,
) -> Result<ExtensionContributionSnapshot, SettingsError> {
    if extensions.len() > MAX_DECLARATIONS
        || contributions.len() > MAX_DECLARATIONS
        || serde_json::to_vec(&extensions)
            .map_err(|error| SettingsError::new(error.to_string()))?
            .len()
            > MAX_BYTES
        || serde_json::to_vec(&contributions)
            .map_err(|error| SettingsError::new(error.to_string()))?
            .len()
            > MAX_BYTES
    {
        return Err(SettingsError::new("拡張宣言が大きすぎます"));
    }
    let mut extension_ids = BTreeSet::new();
    if extensions.iter().any(|entry| {
        !valid_extension_id(&entry.id)
            || !extension_ids.insert(entry.id.clone())
            || entry.version.len() > 128
    }) {
        return Err(SettingsError::new("拡張目録が不正です"));
    }
    let mut settings = ExtensionSettingsCatalog::default();
    let mut translations = ExtensionLocalizations::default();
    let mut core_locales = Vec::new();
    let mut owners = BTreeSet::new();
    let mut chrome_commands = BTreeSet::new();
    let mut chrome_menus = BTreeSet::new();
    let mut chrome_items = BTreeSet::new();
    let mut chrome_menu_items = BTreeSet::new();
    for contribution in &contributions {
        let owner = &contribution.extension_id;
        if !valid_extension_id(owner) || owner == "snowfairy.core" {
            return Err(SettingsError::new(format!("拡張 ID が不正です: {owner}")));
        }
        if !owners.insert(owner.clone()) {
            return Err(SettingsError::new(format!(
                "拡張 ID が重複しています: {owner}"
            )));
        }
        let declaration = &contribution.declaration;
        if declaration
            .translations
            .iter()
            .any(|entry| !valid_extension_id(&entry.target))
        {
            return Err(SettingsError::new("翻訳先の拡張 ID が不正です"));
        }
        declaration.validate(owner).map_err(SettingsError::new)?;
        if let Some(views) = &contribution.views {
            views
                .validate(owner, declaration)
                .map_err(SettingsError::new)?;
        }
        if let Some(chrome) = &contribution.chrome {
            chrome.validate(owner).map_err(SettingsError::new)?;
            let fallback = declaration
                .translations
                .iter()
                .find(|pack| pack.target == *owner && pack.locale == declaration.default_locale);
            let labeled = |label: &sf_protocol::localization::MessageId| {
                fallback.is_some_and(|pack| pack.messages.contains_key(label.as_str()))
            };
            if chrome
                .commands
                .iter()
                .any(|command| !labeled(&command.label))
                || chrome.menus.iter().any(|menu| !labeled(&menu.label))
                || chrome.menu_items.iter().any(|item| !labeled(&item.label))
            {
                return Err(SettingsError::new("パネル外宣言の既定文言がありません"));
            }
            // 提供元内の重複は StaticChrome::validate が正本。ここでは複数
            // 提供元をまたぐ ID 衝突だけを検査する。
            for command in &chrome.commands {
                if !chrome_commands.insert(command.id.clone()) {
                    return Err(SettingsError::new(format!(
                        "パネル外コマンド ID が重複しています: {}",
                        command.id.as_str()
                    )));
                }
            }
            for menu in &chrome.menus {
                if !chrome_menus.insert(menu.id.clone()) {
                    return Err(SettingsError::new(format!(
                        "パネル外メニュー ID が重複しています: {}",
                        menu.id
                    )));
                }
            }
            for item in &chrome.items {
                if !chrome_items.insert(item.id.clone()) {
                    return Err(SettingsError::new(format!(
                        "パネル外バー項目 ID が重複しています: {}",
                        item.id
                    )));
                }
            }
            for item in &chrome.menu_items {
                if !chrome_menu_items.insert(format!("{}/{}", item.menu, item.id)) {
                    return Err(SettingsError::new(format!(
                        "パネル外メニュー項目 ID が重複しています: {}",
                        item.id
                    )));
                }
            }
        }
        settings.register(
            owner,
            declaration
                .settings
                .iter()
                .map(|setting| setting.definition.clone())
                .collect(),
        )?;
        let mut packs = Vec::new();
        for translation in declaration
            .translations
            .iter()
            .filter(|entry| entry.target == *owner)
        {
            packs.push(locale_pack(&translation.locale, &translation.messages)?);
        }
        if !declaration
            .translations
            .iter()
            .any(|entry| entry.target == *owner && entry.locale == declaration.default_locale)
        {
            packs.push(locale_pack(
                &declaration.default_locale,
                &Default::default(),
            )?);
        }
        translations
            .register(
                owner.clone(),
                Some(LocaleId::new(&declaration.default_locale)),
                packs,
            )
            .map_err(|error| SettingsError::new(format!("拡張の翻訳が不正です: {error:?}")))?;
    }
    for contribution in &contributions {
        let mut packs = Vec::new();
        for translation in contribution
            .declaration
            .translations
            .iter()
            .filter(|entry| entry.target != contribution.extension_id)
        {
            if translation.target == "snowfairy.core" {
                if translation.locale.eq_ignore_ascii_case("en-US") {
                    return Err(SettingsError::new("Host の既定言語は置換できません"));
                }
                core_locales.push(locale_pack(&translation.locale, &translation.messages)?);
            }
            packs.push((
                translation.target.clone(),
                locale_pack(&translation.locale, &translation.messages)?,
            ));
        }
        translations
            .register_translations(contribution.extension_id.clone(), packs)
            .map_err(|error| {
                SettingsError::new(format!("翻訳の提供元が重複しています: {error:?}"))
            })?;
    }
    Ok(ExtensionContributionSnapshot(Arc::new(Snapshot {
        extensions,
        contributions,
        settings,
        translations,
        core_locales,
    })))
}

pub(super) fn valid_extension_id(id: &str) -> bool {
    let stem = id.split('.').next().unwrap_or_default();
    let device_number = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|suffix| suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9'))
    };
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
        && !id.ends_with('.')
        && !id.starts_with(".staging-")
        && !["catalog.json", "data", "installed"].contains(&id)
        && !["con", "prn", "aux", "nul"].contains(&stem)
        && !device_number("com")
        && !device_number("lpt")
}
