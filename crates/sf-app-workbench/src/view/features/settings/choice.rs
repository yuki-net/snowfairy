use super::*;
use crate::view::components::{Icon, IconName};
use gpui::{Context, div, px};
use sf_protocol::settings::{SettingKey, SettingValue};
use sf_ui_kit::components::{Popup, PopupPlacement, PopupScope, SurfaceVariant, surface};
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    /// 選択中の値を出したボタンと、候補を浮かせるパネル。
    pub(super) fn render_choice(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = options
            .iter()
            .find(|(value, _)| Some(value) == current)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| self.t("settings.value.unset"));
        let open = self.open_choice == Some(key);
        let keyboard_options = options.clone();
        let keyboard_current = current.cloned();
        let trigger = sf_ui_kit::components::form::control_frame(
            format!("settings-choice-{}", key.as_str()),
            open,
            cx,
        )
        .cursor_pointer()
        .focusable()
        .justify_between()
        .gap_2()
        .child(div().min_w(px(0.0)).truncate().child(selected))
        .child(
            Icon::new(if open {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .size(tokens::size::ICON_SM),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_choice(key, cx)))
        .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
            match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    cx.stop_propagation();
                    this.toggle_choice(key, cx);
                }
                "escape" if this.open_choice == Some(key) => {
                    cx.stop_propagation();
                    this.open_choice = None;
                    cx.notify();
                }
                "up" | "down" if !keyboard_options.is_empty() => {
                    cx.stop_propagation();
                    let index = keyboard_options
                        .iter()
                        .position(|(value, _)| Some(value) == keyboard_current.as_ref())
                        .unwrap_or(0);
                    let next = if event.keystroke.key == "down" {
                        (index + 1).min(keyboard_options.len() - 1)
                    } else {
                        index.saturating_sub(1)
                    };
                    this.choose(key, keyboard_options[next].0.clone(), cx);
                }
                _ => {}
            }
        }));
        // 枠の幅を測り、候補パネルの幅を枠に合わせる。
        let anchor = div()
            .w_full()
            .min_w(px(0.0))
            .on_children_prepainted({
                let slot = self.choice_width.clone();
                move |bounds, _, _| {
                    if let Some(trigger) = bounds.first() {
                        slot.set(trigger.size.width);
                    }
                }
            })
            .child(trigger);
        Popup::new(anchor, PopupPlacement::BelowStart, PopupScope::default())
            .on_dismiss(cx.listener(move |this, _: &(), _, cx| {
                if this.open_choice == Some(key) {
                    this.open_choice = None;
                    cx.notify();
                }
            }))
            .when(open, |popup| {
                popup.content(self.render_choice_panel(key, options, current, cx))
            })
    }

    /// 候補の一覧。幅は選択枠に合わせ、高さは中身なりに伸ばす。
    fn render_choice_panel(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (value, label))| {
                let selected = current == Some(&value);
                div()
                    .id(gpui::SharedString::from(format!(
                        "{}-{index}",
                        key.as_str()
                    )))
                    .debug_selector({
                        let key = key.as_str();
                        move || format!("{key}-{index}")
                    })
                    .w_full()
                    .h(tokens::size::MENU_ROW_HEIGHT)
                    .px_2()
                    .rounded(tokens::radius::MENU_ITEM)
                    .when(selected, |row| row.bg(colors.accent_base))
                    .when(!selected, |row| {
                        row.hover(move |style| style.bg(colors.surface_hover))
                    })
                    .cursor_pointer()
                    .text_size(tokens::typography::FONT_MENU)
                    .text_color(if selected {
                        colors.accent_on_accent
                    } else {
                        colors.text_primary
                    })
                    .flex()
                    .items_center()
                    .child(div().min_w(px(0.0)).truncate().child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose(key, value.clone(), cx);
                        // 同じクリックの mouse up を下の項目へ漏らさないよう、閉じるのは次フレーム。
                        let feature = cx.entity();
                        cx.defer(move |cx| {
                            feature.update(cx, |this, cx| {
                                this.open_choice = None;
                                cx.notify();
                            });
                        });
                    }))
            })
            .collect::<Vec<_>>();
        surface(SurfaceVariant::Menu, cx)
            .debug_selector(|| "settings-choice-panel".into())
            .w(self.choice_width.get())
            .p_1()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::XXS)
                    .children(rows),
            )
    }

    /// 候補のパネルを開閉する。
    fn toggle_choice(&mut self, key: SettingKey, cx: &mut Context<Self>) {
        self.open_hint = None;
        self.open_choice = if self.open_choice == Some(key) {
            None
        } else {
            Some(key)
        };
        cx.notify();
    }
}
