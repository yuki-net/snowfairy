use super::*;
use sf_protocol::settings::{PageAvailability, PageProvider, SettingPage};

impl SettingsFeature {
    /// ページの表示可否は宣言だけから決める。ページ ID は見ない。
    pub(super) fn page_available(&self, page: &SettingPage) -> bool {
        match page.availability {
            PageAvailability::Always => true,
            PageAvailability::Provided { provider } => self.page_provider_available(provider),
        }
    }

    /// 供給元の種類から、この起動構成で実際に使えるかを引く。
    fn page_provider_available(&self, provider: PageProvider) -> bool {
        match provider {
            PageProvider::WebControl => self.web.is_some(),
            PageProvider::ExtensionSettings => self.extension_settings_available(),
        }
    }

    /// 拡張一覧か拡張設定のどちらかが存在すれば、拡張設定ページを出す。
    fn extension_settings_available(&self) -> bool {
        let has_extension = self
            .extension
            .as_ref()
            .and_then(|session| session.snapshot())
            .is_some_and(|snapshot| !snapshot.extensions().is_empty());
        has_extension || !self.extension_rows().is_empty()
    }
}
