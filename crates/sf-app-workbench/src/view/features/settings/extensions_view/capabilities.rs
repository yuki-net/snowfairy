use crate::view::components::{Icon, IconName, TextStyle, card, text};
use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::theme;

impl SettingsFeature {
    pub(super) fn render_extension_capabilities_panel(
        &self,
        info: &sf_app_core::state::HostExtensionCapabilitiesResponse,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let mut panel = card(cx).gap_3().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::Blocks)
                        .size(px(18.0))
                        .color(colors.text_secondary),
                )
                .child(text(
                    TextStyle::Subheading,
                    format!("{}: {}", self.t("settings.extensions.permissions"), info.id),
                    cx,
                )),
        );
        if info.capabilities.is_empty() {
            panel = panel.child(text(
                TextStyle::Muted,
                self.t("settings.extensions.permissions-empty"),
                cx,
            ));
        }
        for capability in &info.capabilities {
            let description = if capability.id == "process.pty" {
                self.t("settings.extensions.pty-description")
            } else {
                format!("{} {}", capability.id, capability.version)
            };
            let status = if capability.approved {
                self.t("settings.extensions.permission-granted")
            } else {
                self.t("settings.extensions.permission-denied")
            };
            let mut row = div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(text(TextStyle::Label, description, cx))
                        .child(text(TextStyle::Caption, status, cx)),
                );
            if capability.supported || capability.approved {
                let request = sf_app_core::state::HostExtensionSetCapabilityRequest {
                    id: info.id.clone(),
                    manifest_digest: info.manifest_digest.clone(),
                    capability: capability.id.clone(),
                    version: capability.version.clone(),
                    approved: !capability.approved,
                };
                let label = if capability.approved {
                    self.t("settings.extensions.permission-revoke")
                } else {
                    self.t("settings.extensions.permission-approve")
                };
                let id = info.id.clone();
                let button =
                    text(TextStyle::Link, label, cx)
                        .flex_shrink_0()
                        .id(gpui::SharedString::from(format!(
                            "capability-{}-{}",
                            id, capability.id
                        )));
                row = row.child(button.when(!self.capability_busy, |button| {
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        this.manage_capabilities(id.clone(), Some(request.clone()), cx)
                    }))
                }));
            } else {
                row = row.child(
                    text(
                        TextStyle::Caption,
                        self.t("settings.extensions.permission-unsupported"),
                        cx,
                    )
                    .flex_shrink_0(),
                );
            }
            panel = panel.child(row);
        }
        panel
    }
}
