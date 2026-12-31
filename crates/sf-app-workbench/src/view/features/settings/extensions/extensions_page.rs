use crate::view::components::{ButtonTone, Icon, IconName, TextStyle, card, text, text_button};
use crate::view::features::settings::*;
use gpui::px;

impl SettingsFeature {
    pub(in crate::view::features::settings) fn render_extensions_page(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let resolved = self
            .extension
            .as_ref()
            .and_then(|session| session.resolved());
        let rows = self
            .extension_rows()
            .into_iter()
            .filter(|row| self.matches_search(&[row.0.clone(), row.1.clone(), row.2.clone()]))
            .map(|(key, label, description, definition)| {
                let current = resolved
                    .as_ref()
                    .and_then(|values| values.extension_setting(&key))
                    .and_then(|value| value.value())
                    .cloned();
                // 真偽値はチェックボックス1つで表す。候補の数では決めない。
                let is_flag = definition.value_kind == sf_protocol::settings::ValueKind::Flag;
                let control = if is_flag && definition.allowed_values.is_none() {
                    let checked = matches!(current, Some(SettingValue::Flag(true)));
                    let key_for_save = key.clone();
                    let on_click = cx.listener(move |this, _, _, cx| {
                        this.save_extension(
                            key_for_save.clone(),
                            Some(SettingValue::flag(!checked)),
                            cx,
                        )
                    });
                    sf_ui_kit::components::form::checkbox(
                        format!("extension-toggle-{key}"),
                        checked,
                        on_click,
                        cx,
                    )
                    .into_any_element()
                } else if let Some(options) = definition.allowed_values.clone() {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(options.into_iter().enumerate().map(|(index, value)| {
                            let selected = current.as_ref() == Some(&value);
                            let text = value_text(&value);
                            let key = key.clone();
                            text_button(
                                gpui::SharedString::from(format!("extension-{key}-{index}")),
                                text,
                                if selected {
                                    ButtonTone::Selected
                                } else {
                                    ButtonTone::Filled
                                },
                                true,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.save_extension(key.clone(), Some(value.clone()), cx)
                                },
                            ))
                        }))
                        .into_any_element()
                } else {
                    let value = current.as_ref().map(value_text).unwrap_or_default();
                    let display = if value.is_empty() {
                        self.t("settings.value.unset")
                    } else {
                        value.clone()
                    };
                    let key = key.clone();
                    let kind = definition.value_kind;
                    text_button(
                        gpui::SharedString::from(format!("extension-edit-{key}")),
                        display,
                        ButtonTone::Filled,
                        true,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_extension(key.clone(), kind, value.clone(), window, cx)
                    }))
                    .into_any_element()
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(text(TextStyle::Body, label, cx))
                    .when(!description.is_empty(), |row| {
                        row.child(text(TextStyle::Caption, description, cx))
                    })
                    .child(
                        div().flex().items_center().gap_2().child(control).child(
                            text_button(
                                gpui::SharedString::from(format!("extension-reset-{key}")),
                                self.t("settings.extensions.reset"),
                                ButtonTone::Quiet,
                                true,
                                cx,
                            )
                            .text_color(theme::colors(cx).text_tertiary)
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.save_extension(key.clone(), None, cx),
                            )),
                        ),
                    )
            })
            .collect::<Vec<_>>();
        let entries = self
            .extension
            .as_ref()
            .and_then(|session| session.snapshot())
            .into_iter()
            .flat_map(|snapshot| snapshot.extensions().to_vec())
            .filter(|entry| {
                let mut haystack = vec![
                    entry.id.clone(),
                    entry.version.clone(),
                    self.t("settings.extensions.title"),
                ];
                if Self::bundled_badge_shown(entry) {
                    haystack.push(self.t("settings.extensions.bundled"));
                }
                self.matches_search(&haystack)
            })
            .collect::<Vec<_>>();
        let mut page = div().w_full().flex().flex_col().gap_4();
        if !entries.is_empty() {
            let count = entries.len();
            page = page
                .child(self.render_extension_section_header(
                    "extensions.section.installed",
                    count,
                    cx,
                ))
                .child(self.render_extension_list(entries, cx));
        }
        if !rows.is_empty() {
            let count = rows.len();
            page = page
                .child(self.render_extension_section_header(
                    "extensions.section.settings",
                    count,
                    cx,
                ))
                .child(card(cx).gap_3().children(rows));
        }
        if let Some(info) = &self.capability_info {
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
                    let text_label = if capability.approved {
                        self.t("settings.extensions.permission-revoke")
                    } else {
                        self.t("settings.extensions.permission-approve")
                    };
                    let id = info.id.clone();
                    let button = text(TextStyle::Link, text_label, cx).flex_shrink_0().id(
                        gpui::SharedString::from(format!("capability-{}-{}", id, capability.id)),
                    );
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
            page = page.child(panel);
        }
        if let Some(edit) = &self.extension_edit {
            page = page.child(
                card(cx)
                    .gap_2()
                    .child(
                        crate::view::components::form::control_frame(
                            "extension-edit".into(),
                            true,
                            cx,
                        )
                        .w_full()
                        .child(edit.input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                text_button(
                                    "extension-save",
                                    self.t("settings.value.save"),
                                    ButtonTone::Selected,
                                    true,
                                    cx,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.commit_extension_edit(cx)),
                                ),
                            )
                            .child(
                                text_button(
                                    "extension-cancel",
                                    self.t("settings.value.cancel"),
                                    ButtonTone::Quiet,
                                    true,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.extension_edit = None;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" {
                            cx.stop_propagation();
                            this.commit_extension_edit(cx);
                        }
                    })),
            );
        }
        page
    }
}
