use super::*;
use crate::view::components::{
    ButtonAlign, ButtonHeight, ButtonOptions, ButtonPadding, ButtonSize, ButtonVariant, Icon,
    IconName, Menu, MenuEntry, MenuItemSpec, Popup, PopupPlacement, PopupScope, button_with, form,
};
use sf_app_shell::runtime::client_adapter::ClientWorkerSubmit;
use sf_ui_kit::{theme, tokens};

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
                let (invitation, current_invite) = match operation {
                    WebOperation::Refresh => (None, access.current_invite(&root)?),
                    WebOperation::Invite => {
                        let address = address.as_deref().ok_or("接続先が選ばれていません")?;
                        (Some(access.invite(&root, address)?), None)
                    }
                    WebOperation::Revoke(id) => {
                        access.revoke(&root, &id)?;
                        (None, None)
                    }
                };
                Ok(WebResult {
                    devices: access.devices(&root),
                    addresses: access.addresses(&root),
                    invitation,
                    current_invite,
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
                        if let Some(current) = result.current_invite {
                            web.connection_url = Some(current);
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

    fn render_web_address_menu(&self, web: &WebState, cx: &mut Context<Self>) -> Menu {
        let entries = web
            .addresses
            .iter()
            .enumerate()
            .map(|(index, address)| {
                let selected = web.selected.as_deref() == Some(address.as_str());
                let pressed = address.clone();
                let click = cx.listener(move |this, _, _, cx| {
                    if let Some(web) = &mut this.web {
                        web.selected = Some(pressed.clone());
                        web.open_addresses = false;
                    }
                    cx.notify();
                });
                MenuEntry::new_with_icon_slot(
                    MenuItemSpec {
                        id: format!("web-address-{index}").into(),
                        label: address.clone().into(),
                        selected,
                        ..MenuItemSpec::default()
                    },
                    false,
                    cx,
                    move |row| {
                        row.debug_selector(move || format!("web-address-option-{index}"))
                            .on_click(click)
                            .into_any_element()
                    },
                )
            })
            .collect();
        Menu::new("web-address-menu", entries).debug_selector("web-address-menu")
    }

    fn render_web_address_choice(
        &self,
        web: &WebState,
        available: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = web
            .selected
            .clone()
            .unwrap_or_else(|| self.t("settings.web.address.unset"));
        let open = web.open_addresses;
        let mut options = ButtonOptions::new(ButtonSize::Md);
        options.variant = ButtonVariant::Field;
        options.height = Some(ButtonHeight::Field);
        options.focused = open;
        options.full_width = true;
        options.padding = ButtonPadding::Wide;
        options.align = ButtonAlign::Between;
        options.disabled = !available;
        let trigger = button_with(
            "web-address",
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap_2()
                .child(div().min_w(px(0.0)).truncate().child(selected))
                .child(
                    Icon::new(if open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .size(tokens::size::ICON_SM),
                ),
            options,
            cx,
        )
        .debug_selector(|| "web-address".into())
        .when(available, |trigger| {
            trigger.focusable().on_click(cx.listener(|this, _, _, cx| {
                if let Some(web) = &mut this.web {
                    web.open_addresses = !web.open_addresses;
                }
                cx.notify();
            }))
        });
        Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
            .on_dismiss(cx.listener(|this, _: &(), _, cx| {
                if let Some(web) = &mut this.web
                    && web.open_addresses
                {
                    web.open_addresses = false;
                    cx.notify();
                }
            }))
            .when(open && available, |popup| {
                popup.content(self.render_web_address_menu(web, cx))
            })
    }

    pub(in crate::view::features::settings) fn render_web_page(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(web) = &self.web else { return div() };
        let available = self.root.is_some() && !web.busy;
        let hint = self
            .render_description_hint(
                "host-address",
                "settings.field.host-address.description",
                cx,
            )
            .into_any_element();
        let colors = theme::colors(cx);
        let address_row = form::field_row(
            form::field_label(self.t("settings.field.host-address"), Some(hint), cx),
            self.render_web_address_choice(web, available, cx),
        );
        let invite = self.render_invite_section(web, available, cx);
        let clients = self.render_clients_section(web, available, cx);
        div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(tokens::spacing::LG)
            .rounded(tokens::radius::SURFACE)
            .bg(colors.surface_raised)
            .px(tokens::spacing::LG)
            .py(tokens::spacing::MD)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(tokens::typography::FONT_HEADING)
                    .line_height(tokens::typography::LINE_HEIGHT_HEADING)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(self.t("settings.page.connection.host")),
            )
            .child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::MD)
                    .child(address_row)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(tokens::spacing::MD)
                            .pt(tokens::spacing::XS)
                            .child(self.web_section_label("settings.section.host.invite", cx))
                            .child(invite),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(tokens::spacing::MD)
                            .pt(tokens::spacing::XS)
                            .child(self.web_section_label("settings.section.host.clients", cx))
                            .child(clients),
                    )
                    .when(!web.message.is_empty(), |sections| {
                        sections.child(
                            div()
                                .text_size(tokens::typography::FONT_CAPTION)
                                .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                                .text_color(colors.text_tertiary)
                                .child(web.message.clone()),
                        )
                    }),
            )
    }
}
