//! 上部バーに置くパネルの入口。`placement: header` の宣言を題名のボタンで開く。

use gpui::{Context, Entity, KeyDownEvent, Render, Subscription, Window, div, prelude::*, px};
use sf_ui_kit::components::{
    Icon, IconName, Popup, PopupPlacement, PopupScope, ScrollAxis, SurfaceVariant, floating_panel,
    header_button, scroll_viewport,
};
use sf_ui_kit::{theme, tokens};

use super::V2PanelsFeature;
use super::feature::PanelKey;

const PANEL_WIDTH: f32 = 340.0;
const PANEL_HEIGHT: f32 = 420.0;

pub(crate) struct PanelsHeader {
    feature: Entity<V2PanelsFeature>,
    _observe: Subscription,
}

impl PanelsHeader {
    pub(crate) fn new(feature: Entity<V2PanelsFeature>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&feature, |_, _, cx| cx.notify());
        Self {
            feature,
            _observe: observe,
        }
    }
}

impl Render for PanelsHeader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let feature = self.feature.read(cx);
        let open = feature.header_open.clone();
        let entries: Vec<_> = feature
            .panels
            .iter()
            .filter(|panel| panel.header)
            .map(|panel| {
                let title = panel
                    .title
                    .clone()
                    .unwrap_or_else(|| panel.extension_id.clone());
                (PanelKey::of(panel), title)
            })
            .collect();
        let mut row = div().flex().flex_row().items_center().gap_1();
        for (index, (key, title)) in entries.into_iter().enumerate() {
            let is_open = open.as_ref() == Some(&key);
            let toggled = key.clone();
            let trigger = header_button(
                ("header-extension-panel", index),
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(title)
                    .child(Icon::new(IconName::ChevronDown).size(tokens::size::ICON_SM)),
                cx,
            )
            .debug_selector(|| "extension-header-trigger".into())
            .when(is_open, |button| {
                button.bg(theme::colors(cx).button_background_focused)
            })
            .on_click(cx.listener(move |header, _, _, cx| {
                header
                    .feature
                    .update(cx, |feature, cx| feature.toggle_header(toggled.clone(), cx));
            }));
            let content = is_open.then(|| {
                let (body, scroll) = self.feature.update(cx, |feature, cx| {
                    (
                        feature.render_panel(&key, cx),
                        feature.header_scroll.clone(),
                    )
                });
                floating_panel(
                    ("header-extension-content", index),
                    SurfaceVariant::Menu,
                    cx,
                )
                .w(px(PANEL_WIDTH))
                .h(px(PANEL_HEIGHT))
                .p_2()
                .occlude()
                .child(scroll_viewport(
                    ("header-extension-scroll", index),
                    ScrollAxis::Vertical,
                    &scroll,
                    div().w_full().children(body),
                    cx,
                ))
            });
            let dismiss = cx.listener(|header, _: &(), _, cx| {
                header
                    .feature
                    .update(cx, |feature, cx| feature.close_header(cx));
            });
            row = row.child(
                div()
                    .on_key_down(cx.listener(|header, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            header
                                .feature
                                .update(cx, |feature, cx| feature.close_header(cx));
                        }
                    }))
                    .child(
                        Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
                            .on_dismiss(dismiss)
                            .when_some(content, |popup, content| popup.content(content)),
                    ),
            );
        }
        row
    }
}
