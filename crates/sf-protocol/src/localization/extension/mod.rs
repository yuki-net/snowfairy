use std::collections::{BTreeMap, btree_map::Entry};

use crate::localization::{ActiveLocale, LocaleId, LocalePack, MessageId, resolve_with_fallback};

/// 拡張ごとの表示言語を所有する。各拡張は自分の文言だけを解決する。
#[derive(Default)]
pub struct ExtensionLocalizations {
    extensions: BTreeMap<String, ExtensionPacks>,
    translations: BTreeMap<(String, LocaleId), TranslationPack>,
}

struct TranslationPack {
    provider: String,
    pack: LocalePack,
}

struct ExtensionPacks {
    fallback: LocaleId,
    packs: BTreeMap<LocaleId, LocalePack>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionLocalizationError {
    EmptyExtensionId,
    DuplicateExtension(String),
    DuplicateLocale(LocaleId),
    MissingFallback(LocaleId),
    DuplicateTranslation {
        extension_id: String,
        locale: LocaleId,
    },
}

impl ExtensionLocalizations {
    /// 拡張の文言をまとめて登録する。既定言語を省略した場合は en-US を使う。
    /// 登録に失敗した場合は既存の登録を変更しない。
    pub fn register(
        &mut self,
        extension_id: impl Into<String>,
        fallback: Option<LocaleId>,
        packs: impl IntoIterator<Item = LocalePack>,
    ) -> Result<(), ExtensionLocalizationError> {
        let extension_id = extension_id.into();
        if extension_id.is_empty() {
            return Err(ExtensionLocalizationError::EmptyExtensionId);
        }
        if self.extensions.contains_key(&extension_id) {
            return Err(ExtensionLocalizationError::DuplicateExtension(extension_id));
        }
        let fallback = fallback.unwrap_or_else(|| LocaleId::new("en-US"));
        let mut locales = BTreeMap::new();
        for pack in packs {
            let id = pack.manifest.id.clone();
            match locales.entry(id.clone()) {
                Entry::Occupied(_) => return Err(ExtensionLocalizationError::DuplicateLocale(id)),
                Entry::Vacant(entry) => {
                    entry.insert(pack);
                }
            }
        }
        if !locales.contains_key(&fallback) {
            return Err(ExtensionLocalizationError::MissingFallback(fallback));
        }
        self.extensions.insert(
            extension_id,
            ExtensionPacks {
                fallback,
                packs: locales,
            },
        );
        Ok(())
    }

    /// 拡張を解除する。別の拡張の文言には影響しない。
    pub fn unregister(&mut self, extension_id: &str) -> bool {
        self.extensions.remove(extension_id).is_some()
    }

    /// 言語パックが他の拡張に提供する翻訳をまとめて登録する。
    /// 同じ拡張と言語の提供元が重複する場合は、既存の登録を変えない。
    pub fn register_translations(
        &mut self,
        provider: impl Into<String>,
        packs: impl IntoIterator<Item = (String, LocalePack)>,
    ) -> Result<(), ExtensionLocalizationError> {
        let provider = provider.into();
        if provider.is_empty() {
            return Err(ExtensionLocalizationError::EmptyExtensionId);
        }
        let mut pending = BTreeMap::new();
        for (target, pack) in packs {
            if target.is_empty() {
                return Err(ExtensionLocalizationError::EmptyExtensionId);
            }
            let locale = pack.manifest.id.clone();
            let key = (target.clone(), locale.clone());
            if self.translations.contains_key(&key) || pending.contains_key(&key) {
                return Err(ExtensionLocalizationError::DuplicateTranslation {
                    extension_id: target,
                    locale,
                });
            }
            pending.insert(
                key,
                TranslationPack {
                    provider: provider.clone(),
                    pack,
                },
            );
        }
        self.translations.extend(pending);
        Ok(())
    }

    /// 言語パックの無効化時に、その提供元の翻訳だけを外す。
    pub fn unregister_translations(&mut self, provider: &str) {
        self.translations
            .retain(|_, translation| translation.provider != provider);
    }

    /// 選択言語、拡張の既定言語の順に探し、無い場合はメッセージ ID を返す。
    pub fn resolve(&self, extension_id: &str, active: &LocaleId, message: &MessageId) -> String {
        let Some(extension) = self.extensions.get(extension_id) else {
            return message.as_str().to_owned();
        };
        resolve_with_fallback(active, &extension.fallback, message, |locale, message| {
            extension
                .packs
                .get(locale)
                .and_then(|pack| pack.resolve(message))
                .or_else(|| {
                    self.translations
                        .get(&(extension_id.to_owned(), locale.clone()))
                        .and_then(|translation| translation.pack.resolve(message))
                })
        })
    }

    /// アプリが公開する現在言語の契約を通して解決する。
    /// 拡張の文言データは拡張側が保持し、現在言語と規則だけをアプリから受け取る。
    pub fn resolve_for(
        &self,
        extension_id: &str,
        context: &impl ActiveLocale,
        message: &MessageId,
    ) -> String {
        self.resolve(extension_id, context.active_locale(), message)
    }
}

#[cfg(test)]
mod tests;
