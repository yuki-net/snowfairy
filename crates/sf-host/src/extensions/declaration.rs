use super::*;
use sf_host_extensions_entry::VerifiedPackage;

/// 本体の翻訳先。manifest で `target` を省いた言語パックはここへ向く。
pub(super) const CORE_TRANSLATION_TARGET: &str = "snowfairy.core";
/// クライアントが固定で持つ既定言語。言語パックでの置き換えは受理しない。
pub(super) const CORE_DEFAULT_LOCALE: &str = "en-US";
/// 宣言 1 file の上限。
const MAX_DECLARATION_BYTES: usize = 256 * 1024;

/// 1 package の client 向け宣言を組み立てる。
///
/// 宣言の実体は `contributions.json`。manifest の `localizations` は同じ宣言へ合成する。
/// 契約・大きさ・内容のいずれかが不正なら理由を返し、宣言は公開しない。
pub(super) fn declaration(
    package: &mut VerifiedPackage,
    id: &ExtensionPackageId,
) -> Result<Option<sf_protocol::wire::HostExtensionContributions>, String> {
    let view_bytes = package.files.remove("views.json");
    let views_declared = package
        .manifest
        .requires_contract(sf_protocol::extension_ui::STATIC_VIEWS_CONTRACT);
    let chrome_bytes = package.files.remove("chrome.json");
    let chrome_declared = package
        .manifest
        .requires_contract(sf_protocol::extension_ui::STATIC_CHROME_CONTRACT);
    if view_bytes.is_some() != views_declared
        || chrome_bytes.is_some() != chrome_declared
        || ((view_bytes.is_some() || chrome_bytes.is_some())
            && !package.files.contains_key("contributions.json"))
        || view_bytes
            .as_ref()
            .is_some_and(|bytes| bytes.len() > MAX_DECLARATION_BYTES)
        || chrome_bytes
            .as_ref()
            .is_some_and(|bytes| bytes.len() > MAX_DECLARATION_BYTES)
    {
        return Err("表示宣言または契約が不正です".to_owned());
    }
    // 言語パックも宣言の一部なので、読めない pack は package 全体の失敗にする。
    let translations = manifest_translations(package)?;
    let contributions = package.files.remove("contributions.json");
    if (contributions.is_some() || !translations.is_empty())
        && !package
            .manifest
            .requires_contract(sf_protocol::extension_ui::STATIC_CONTRIBUTIONS_CONTRACT)
    {
        return Err("拡張宣言の契約が指定されていません".to_owned());
    }
    let Some(bytes) = contributions else {
        if translations.is_empty() {
            return Ok(None);
        }
        // 言語パックだけを宣言する拡張にも、`contributions.json` と同じ形の宣言を渡す。
        let declaration = sf_protocol::extension_ui::StaticContributions {
            schema: 1,
            default_locale: CORE_DEFAULT_LOCALE.to_owned(),
            settings: Vec::new(),
            translations,
            themes: Vec::new(),
        };
        declaration
            .validate(id.as_str())
            .map_err(|_| "拡張宣言が不正です".to_owned())?;
        return Ok(Some(sf_protocol::wire::HostExtensionContributions {
            extension_id: id.as_str().to_owned(),
            declaration,
            views: None,
            chrome: None,
        }));
    };
    if bytes.len() > MAX_DECLARATION_BYTES {
        return Err("拡張宣言のサイズが上限を超えています".to_owned());
    }
    let mut declaration: sf_protocol::extension_ui::StaticContributions =
        serde_json::from_slice(&bytes).map_err(|_| "拡張宣言が不正です".to_owned())?;
    // 重複や本体の英語の置き換えは validate が拒否する。
    declaration.translations.extend(translations);
    declaration
        .validate(id.as_str())
        .map_err(|_| "拡張宣言が不正です".to_owned())?;
    let views = match view_bytes {
        None => None,
        Some(bytes) => {
            let views: sf_protocol::extension_ui::StaticViews =
                serde_json::from_slice(&bytes[..]).map_err(|_| "表示宣言が不正です".to_owned())?;
            if views.validate(id.as_str(), &declaration).is_err() {
                return Err("表示宣言が不正です".to_owned());
            }
            Some(views)
        }
    };
    let chrome = match chrome_bytes {
        None => None,
        Some(bytes) => {
            let chrome: sf_protocol::extension_ui::StaticChrome =
                serde_json::from_slice(&bytes[..])
                    .map_err(|_| "パネル外宣言が不正です".to_owned())?;
            if chrome.validate(id.as_str()).is_err() {
                return Err("パネル外宣言が不正です".to_owned());
            }
            Some(chrome)
        }
    };
    Ok(Some(sf_protocol::wire::HostExtensionContributions {
        extension_id: id.as_str().to_owned(),
        declaration,
        views,
        chrome,
    }))
}

/// manifest の `localizations` を、client へ渡す翻訳宣言へ変換する。
fn manifest_translations(
    package: &VerifiedPackage,
) -> Result<Vec<sf_protocol::extension_ui::ContributedTranslation>, String> {
    let localizations = package.localizations().map_err(|error| error.to_string())?;
    Ok(localizations
        .iter()
        .map(
            |localization| sf_protocol::extension_ui::ContributedTranslation {
                target: localization
                    .target
                    .clone()
                    .unwrap_or_else(|| CORE_TRANSLATION_TARGET.to_owned()),
                locale: localization.locale.clone(),
                messages: localization.messages().clone(),
            },
        )
        .collect())
}
