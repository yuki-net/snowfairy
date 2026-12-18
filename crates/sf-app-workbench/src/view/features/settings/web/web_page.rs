use super::*;
use crate::view::components::{ButtonTone, TextStyle, text, text_button};

use sf_app_shell::runtime::client_adapter::ClientWorkerSubmit;
impl SettingsFeature {
    pub(in crate::view::features::settings) fn web_request(
        &mut self,
        operation: WebOperation,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(web) = &mut self.web else { return };
        if web.busy {
            return;
        }
        let address = web.selected.clone();
        web.busy = true;
        web.message.clear();
        let generation = web.generation;
        let worker = web.worker.clone();
        let admitted = worker.submit(
            cx,
            move |access| {
                let invitation = match operation {
                    WebOperation::Refresh => None,
                    WebOperation::Invite => {
                        let address = address.as_deref().ok_or("接続先が選ばれていません")?;
                        Some(access.invite(&root, address)?)
                    }
                    WebOperation::Revoke(id) => {
                        access.revoke(&root, &id)?;
                        None
                    }
                };
                // 操作自体が成功していれば、一覧の取得失敗で招待を捨てない。
                Ok(WebResult {
                    devices: access.devices(&root),
                    addresses: access.addresses(&root),
                    invitation,
                })
            },
            move |this, result, cx| {
                let copied = this.t("settings.web.copied");
                let Some(web) = &mut this.web else { return };
                if web.generation != generation {
                    return;
                }
                web.busy = false;
                match result {
                    Ok(result) => {
                        match result.devices {
                            Ok(devices) => web.devices = devices,
                            Err(error) => web.message = error,
                        }
                        match result.addresses {
                            Ok(addresses) => {
                                web.addresses = addresses;
                                // 候補が入れ替わったら、選択中の 1 本が残っているか確かめる。
                                if !web
                                    .addresses
                                    .iter()
                                    .any(|address| Some(address) == web.selected.as_ref())
                                {
                                    web.selected = web.addresses.first().cloned();
                                }
                            }
                            Err(error) => web.message = error,
                        }
                        if let Some(invitation) = result.invitation {
                            let value = invitation.to_string();
                            web.connection_url = Some(value.clone());
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                            web.message = copied;
                        }
                    }
                    Err(error) => web.message = error,
                }
                cx.notify();
            },
        );
        if let Err(error) = admitted
            && let Some(web) = &mut self.web
        {
            web.busy = false;
            web.message = error;
        }
        cx.notify();
    }

    pub(super) fn web_button(
        &self,
        id: &'static str,
        label: &str,
        operation: WebOperation,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        text_button(id, self.t(label), ButtonTone::Subtle, enabled, cx)
            .debug_selector(|| id.into())
            .when(enabled, |button| {
                // focusable によりフォーカス中の Enter/Space が on_click を呼ぶ。
                button.focusable().on_click(
                    cx.listener(move |this, _, _, cx| this.web_request(operation.clone(), cx)),
                )
            })
    }

    /// 接続先の候補から 1 本を選ぶ。招待リンクには選んだ 1 本だけを入れる。
    pub(super) fn render_web_address_picker(
        &self,
        web: &WebState,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let selected = web
            .selected
            .clone()
            .unwrap_or_else(|| self.t("settings.web.address.unset"));
        let options = web.addresses.clone();
        let open = web.open_addresses;
        let current = web.selected.clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(text(TextStyle::Muted, self.t("settings.web.address"), cx))
            .child(
                text_button("web-address", selected, ButtonTone::Outlined, enabled, cx)
                    .debug_selector(|| "web-address".into())
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Icon::new(IconName::ChevronDown))
                    .when(enabled, |row| {
                        row.focusable().on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(web) = &mut this.web {
                                web.open_addresses = !web.open_addresses;
                            }
                            cx.notify();
                        }))
                    }),
            )
            .when(open, |column| {
                column.children(options.into_iter().enumerate().map(|(index, address)| {
                    let chosen = current.as_deref() == Some(address.as_str());
                    let label = address.clone();
                    let pressed = address.clone();
                    text_button(
                        ("web-address-option", index),
                        label,
                        if chosen {
                            ButtonTone::Selected
                        } else {
                            ButtonTone::Filled
                        },
                        true,
                        cx,
                    )
                    .debug_selector(move || format!("web-address-option-{index}"))
                    .focusable()
                    .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                        if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            return;
                        }
                        cx.stop_propagation();
                        if let Some(web) = &mut this.web {
                            web.selected = Some(pressed.clone());
                            web.open_addresses = false;
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(web) = &mut this.web {
                            web.selected = Some(address.clone());
                            web.open_addresses = false;
                        }
                        cx.notify();
                    }))
                }))
            })
    }

    /// Web 招待と端末管理のページ。ページ配信の開始/停止は持たない。
    pub(in crate::view::features::settings) fn render_web_page(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(web) = &self.web else { return div() };
        let available = self.root.is_some() && !web.busy;
        let mut content = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap_4()
            .child(text(TextStyle::PageTitle, self.t("settings.web.title"), cx))
            .child(text(
                TextStyle::Muted,
                self.t("settings.web.description"),
                cx,
            ))
            .child(self.render_web_address_picker(web, available, cx))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(self.web_button(
                        "web-refresh",
                        "settings.web.refresh",
                        WebOperation::Refresh,
                        available,
                        cx,
                    ))
                    .child(self.web_button(
                        "web-invite",
                        "settings.web.invite",
                        WebOperation::Invite,
                        available && web.selected.is_some(),
                        cx,
                    )),
            )
            .child(self.render_web_value_row(
                "web-invite-url",
                "settings.web.invite-url",
                web.connection_url.clone(),
                WebValueCopy {
                    label: "settings.web.copy-invite-url",
                    copied_label: "settings.web.copied",
                    operation: None,
                },
                cx,
            ))
            .child(text(TextStyle::Label, web.message.clone(), cx))
            .child(text(
                TextStyle::Subheading,
                self.t("settings.web.devices"),
                cx,
            ));
        for (index, device) in web.devices.iter().enumerate() {
            let id = device.id.clone();
            let label = format!("{}  ·  {}  ·  {}", device.name, device.kind, device.status);
            let can_revoke = available && !device.is_current && device.status != "revoked";
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(text(TextStyle::Label, label, cx))
                    .child(if device.is_current {
                        text(TextStyle::Small, self.t("settings.web.this-device"), cx)
                            .into_any_element()
                    } else {
                        text_button(
                            ("web-revoke", index),
                            self.t("settings.web.revoke"),
                            ButtonTone::Quiet,
                            can_revoke,
                            cx,
                        )
                        .when(can_revoke, |button| {
                            button
                                .focusable()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.web_request(WebOperation::Revoke(id.clone()), cx)
                                }))
                        })
                        .into_any_element()
                    }),
            );
        }
        content
    }
}
