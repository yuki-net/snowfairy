use crate::view::components::{ButtonTone, TextStyle, badge, text, text_button};
use crate::view::features::settings::*;

impl SettingsFeature {
    /// 一覧の操作欄に同梱バッジを出すか。
    ///
    /// 同梱拡張はバッジだけを表示し、操作（トグル・削除）を出さない。取り外しは
    /// Host 側で `BUNDLED_EXTENSION` として拒否される (#463) ため、この画面には
    /// 削除操作自体が無い。万一削除が試みられた場合の error は `message` にそのまま出る。
    pub(in crate::view::features::settings) fn bundled_badge_shown(
        entry: &sf_app_core::state::HostExtension,
    ) -> bool {
        entry.bundled
    }

    /// 同梱拡張のバッジ。クリックできる操作ではない。
    pub(super) fn render_bundled_badge(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let selector = format!("extension-bundled-{id}");
        badge(
            gpui::SharedString::from(selector.clone()),
            self.t("settings.extensions.bundled"),
            cx,
        )
        .debug_selector(move || selector.clone())
        .into_any_element()
    }

    #[cfg(not(target_family = "wasm"))]
    pub(in crate::view::features::settings) fn can_manage_extensions(&self) -> bool {
        self.extension_manager.is_some()
    }

    #[cfg(target_family = "wasm")]
    pub(in crate::view::features::settings) fn can_manage_extensions(&self) -> bool {
        sf_app_core::state::web_host::can_manage_extensions()
    }

    pub(super) fn render_extension_action(
        &self,
        id: String,
        enabled: bool,
        allowed: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if !self.can_manage_extensions() || !allowed {
            return text(
                TextStyle::Caption,
                self.t("settings.extensions.read-only"),
                cx,
            )
            .into_any_element();
        }
        let selector = format!("extension-toggle-{id}");
        let label = self.t(if enabled {
            "settings.extensions.disable"
        } else {
            "settings.extensions.enable"
        });
        text_button(
            gpui::SharedString::from(selector.clone()),
            label,
            ButtonTone::Filled,
            true,
            cx,
        )
        .debug_selector(move || selector.clone())
        .when(!self.extension_management_busy, |button| {
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.set_extension_enabled(id.clone(), !enabled, cx)
            }))
        })
        .into_any_element()
    }
}
