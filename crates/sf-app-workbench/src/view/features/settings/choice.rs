use super::*;
use crate::view::components::{
    ButtonAlign, ButtonHeight, ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, Menu,
    MenuEntry, MenuItemSpec, button_with,
};
use gpui::{Context, div, px};
use sf_protocol::settings::{SettingKey, SettingValue};
use sf_ui_kit::components::{Popup, PopupPlacement, PopupScope};
use sf_ui_kit::tokens;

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
        let mut button = ButtonOptions::new(ButtonSize::Md);
        button.variant = ButtonVariant::Field;
        button.height = Some(ButtonHeight::Field);
        button.focused = open;
        button.full_width = true;
        button.padding = crate::view::components::ButtonPadding::Wide;
        button.align = ButtonAlign::Between;
        let trigger = button_with(
            gpui::ElementId::Name(format!("settings-choice-{}", key.as_str()).into()),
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
            button,
            cx,
        )
        .debug_selector({
            let key = key.as_str();
            move || format!("settings-choice-{}", key)
        })
        .focusable()
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_choice(key, cx)))
        .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
            match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    cx.stop_propagation();
                    this.toggle_choice(key, cx);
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
        Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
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

    /// 候補の一覧。幅は中身の fit、高さは行数なりに伸ばす。
    fn render_choice_panel(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> Menu {
        let entries = options
            .into_iter()
            .enumerate()
            .map(|(index, (value, label))| {
                let selected = current == Some(&value);
                let spec = MenuItemSpec {
                    id: gpui::SharedString::from(format!("{}-{index}", key.as_str())),
                    label: label.into(),
                    selected,
                    enabled: true,
                    ..MenuItemSpec::default()
                };
                let debug_key = key.as_str();
                let on_click = cx.listener(move |this, _, _, cx| {
                    this.choose(key, value.clone(), cx);
                    // 同じクリックの mouse up を下の項目へ漏らさないよう、閉じるのは次フレーム。
                    let feature = cx.entity();
                    cx.defer(move |cx| {
                        feature.update(cx, |this, cx| {
                            this.open_choice = None;
                            cx.notify();
                        });
                    });
                });
                MenuEntry::new_with_icon_slot(spec, false, cx, move |row| {
                    row.debug_selector(move || format!("{debug_key}-{index}"))
                        .on_click(on_click)
                        .into_any_element()
                })
            })
            .collect::<Vec<_>>();
        Menu::new("settings-choice-panel", entries).debug_selector("settings-choice-panel")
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
