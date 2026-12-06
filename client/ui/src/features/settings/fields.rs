use super::*;
use crate::components::{Icon, IconName};
use crate::features::settings_coordinator::Change;
use client_ui_kit::components::{Popup, PopupPlacement, PopupScope, SurfaceVariant, surface};
use client_ui_kit::{theme, tokens};
use gpui::{Context, Focusable, Window, canvas, div, px};
use protocol_types::settings::{
    Label, OptionSource, SettingControl, SettingDefinition, SettingKey, SettingOption,
    SettingValue, ValueKind,
};

impl SettingsFeature {
    /// 候補を持たない値を編集する。確定するまで保存しない。
    pub(super) fn begin_text_edit(
        &mut self,
        key: SettingKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.as_ref().is_some_and(|edit| edit.key == key) {
            return;
        }
        let current = self.values.text(key).unwrap_or_default().to_owned();
        let placeholder = self.t("settings.value.placeholder");
        let input = cx.new(|cx| crate::components::SearchInput::plain(&placeholder, cx));
        input.update(cx, |input, cx| input.set_text(current.clone(), cx));
        crate::gpui_compat::focus(window, &input.read(cx).focus_handle(cx), cx);
        let subscription = cx.subscribe(&input, |this, _, event, cx| {
            let crate::components::SearchInputEvent::Changed(text) = event;
            if let Some(edit) = this.editing.as_mut() {
                edit.draft = text.clone();
            }
            cx.notify();
        });
        self.editing = Some(TextEdit {
            key,
            input,
            draft: current,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn commit_text_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        let kind = protocol_types::settings::catalog()
            .definition(edit.key)
            .map(|definition| definition.value_kind);
        let draft = edit.draft.trim().to_owned();
        match kind {
            // 数値として読めない入力は捨て、保存済みの値を残す。
            Some(ValueKind::Integer) => {
                if let Ok(number) = draft.parse::<i64>() {
                    self.choose(edit.key, SettingValue::integer(number), cx);
                }
            }
            _ if draft.is_empty() => {
                self.coordinator
                    .update(cx, |coordinator, cx| coordinator.clear(edit.key, cx));
            }
            _ => self.choose(edit.key, SettingValue::text(draft), cx),
        }
        cx.notify();
    }

    pub(super) fn cancel_text_edit(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }

    /// 保存する値は定義データの候補から来るため、UI 側で型を組み立てない。
    ///
    /// 配布元が実際に変わったときだけ、以前の場所を同じ操作で消す。場所の意味は取得元
    /// ごとに変わるため、別の取得元へ古い path/URL を流用しない。同じ取得元の再選択では
    /// 保存済みの場所を残す。
    pub(crate) fn choose(&mut self, key: SettingKey, value: SettingValue, cx: &mut Context<Self>) {
        let source_changed = key == protocol_types::settings::UPDATE_SOURCE
            && self.values.text(protocol_types::settings::UPDATE_SOURCE) != value.as_text();
        let changes = if source_changed {
            Change::update(vec![
                (key, Some(value)),
                (protocol_types::settings::UPDATE_SOURCE_LOCATION, None),
            ])
        } else {
            Change::set(key, value)
        };
        self.coordinator
            .update(cx, |coordinator, cx| coordinator.change(changes, cx));
    }

    /// 1項目は定義データだけで決まる。値の保存キーも定義から取る。
    ///
    /// 説明は常時出さず、見出しの印を押したときだけ浮かせる。
    /// コントロールは値の形で決める。真偽はチェック、数値と文字列は入力欄、
    /// 候補が2つだけなら開かずに切り替えられる2分割、それ以外はパネル。
    pub(super) fn render_field(
        &self,
        definition: &SettingDefinition,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let key = definition.key;
        let current = self.effective_value(definition, cx);
        let mut label = div()
            .w(px(150.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .text_size(tokens::typography::FONT_SM)
            .text_color(theme::colors(cx).text_primary)
            .child(self.t(definition.label));
        if let Some(description) = definition.description {
            label = label.child(self.render_description_hint(key.as_str(), description, cx));
        }
        let control = match definition.value_kind {
            ValueKind::Flag => self
                .render_flag(key, current.as_ref(), cx)
                .into_any_element(),
            ValueKind::Integer => self
                .render_value_field(key, current.as_ref(), cx)
                .into_any_element(),
            ValueKind::Text => match &definition.control {
                SettingControl::Choice(_) => {
                    let options = self.options(definition, cx);
                    if options.len() == 2 {
                        self.render_segments(key, options, current.as_ref(), cx)
                            .into_any_element()
                    } else {
                        self.render_choice(key, options, current.as_ref(), cx)
                            .into_any_element()
                    }
                }
                SettingControl::Text => self
                    .render_value_field(key, current.as_ref(), cx)
                    .into_any_element(),
            },
        };
        div()
            .w_full()
            .flex()
            .items_start()
            .gap_4()
            .child(label)
            .child(div().flex_1().min_w(px(0.0)).child(control))
    }

    /// 真偽値はチェックボックス1つで出す。
    fn render_flag(
        &self,
        key: SettingKey,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let checked = matches!(current, Some(SettingValue::Flag(true)));
        let box_color = if checked {
            colors.text_accent
        } else {
            colors.border_default
        };
        div()
            .id(gpui::SharedString::from(format!(
                "settings-flag-{}",
                key.as_str()
            )))
            .debug_selector({
                let key = key.as_str();
                move || format!("settings-flag-{key}")
            })
            .size(px(16.0))
            .flex_shrink_0()
            .rounded(px(4.0))
            .border_1()
            .border_color(box_color)
            .when(checked, |box_| box_.bg(colors.text_accent))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(checked, |box_| {
                box_.child(Icon::new(IconName::Check).size(px(11.0)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.choose(key, SettingValue::flag(!checked), cx);
            }))
    }

    /// 候補が2つだけの項目は、開かずに切り替えられる2分割で出す。
    fn render_segments(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let segments = options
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
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .justify_center()
                    .px_3()
                    .py_1()
                    .rounded(px(4.0))
                    .when(selected, |segment| {
                        segment.bg(colors.button_background_selected)
                    })
                    .hover(move |style| style.bg(colors.button_background_hover))
                    .cursor_pointer()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(if selected {
                        colors.text_primary
                    } else {
                        colors.text_secondary
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_choice = None;
                        this.open_hint = None;
                        this.choose(key, value.clone(), cx);
                    }))
            })
            .collect::<Vec<_>>();
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .p_1()
            .rounded(tokens::radius::CONTROL)
            .bg(colors.floating_background)
            .children(segments)
    }

    /// 数値と文字列は、行の中へ直接置いた入力欄で編集する。
    fn render_value_field(
        &self,
        key: SettingKey,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let editing = self.editing.as_ref().filter(|edit| edit.key == key);
        let shown = current
            .and_then(|value| match value {
                SettingValue::Text(text) => Some(text.clone()),
                SettingValue::Integer(number) => Some(number.to_string()),
                SettingValue::Flag(flag) => Some(flag.to_string()),
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| self.t("settings.value.unset"));
        let mut field = div()
            .id(gpui::SharedString::from(format!(
                "settings-value-{}",
                key.as_str()
            )))
            .debug_selector({
                let key = key.as_str();
                move || format!("settings-value-{key}")
            })
            .w_full()
            .min_w(px(0.0))
            .px_3()
            .rounded(tokens::radius::CONTROL)
            .bg(colors.floating_background)
            .text_size(tokens::typography::FONT_SM)
            .text_color(colors.text_primary)
            .flex()
            .items_center();
        match editing {
            Some(edit) => {
                field = field
                    .py_1()
                    .child(edit.input.clone())
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                        match event.keystroke.key.as_str() {
                            "enter" => {
                                cx.stop_propagation();
                                this.commit_text_edit(cx);
                            }
                            "escape" => {
                                cx.stop_propagation();
                                this.cancel_text_edit(cx);
                            }
                            _ => {}
                        }
                    }));
            }
            None => {
                field = field
                    .py_2()
                    .cursor_pointer()
                    .child(div().min_w(px(0.0)).truncate().child(shown))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.begin_text_edit(key, window, cx)
                    }));
            }
        }
        field
    }

    /// 選択中の値を出したボタンと、候補を浮かせるパネル。
    fn render_choice(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let selected = options
            .iter()
            .find(|(value, _)| Some(value) == current)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| self.t("settings.value.unset"));
        let open = self.open_choice == Some(key);
        let keyboard_options = options.clone();
        let keyboard_current = current.cloned();
        let trigger = div()
            .id(gpui::SharedString::from(format!(
                "settings-choice-{}",
                key.as_str()
            )))
            .debug_selector({
                let key = key.as_str();
                move || format!("settings-choice-{key}")
            })
            .relative()
            .w_full()
            .px_3()
            .py_2()
            .rounded(tokens::radius::CONTROL)
            .bg(colors.floating_background)
            .hover(move |style| style.bg(colors.button_background_hover))
            .cursor_pointer()
            .focusable()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .text_size(tokens::typography::FONT_SM)
            .text_color(colors.text_primary)
            // 枠の実測幅を覚えて、候補パネルの幅を枠に合わせる。
            .child(
                canvas(
                    {
                        let slot = self.choice_width.clone();
                        move |bounds, _, _| slot.set(bounds.size.width)
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .left_0()
                .top_0()
                .size_full(),
            )
            .child(div().min_w(px(0.0)).truncate().child(selected))
            .child(
                Icon::new(if open {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                })
                .size(px(12.0)),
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
                    .px_3()
                    .py_2()
                    .rounded(tokens::radius::CONTROL)
                    .when(selected, |row| row.bg(colors.button_background_selected))
                    .hover(move |style| style.bg(colors.button_background_hover))
                    .cursor_pointer()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(colors.text_primary)
                    .child(label)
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
            .child(div().w_full().flex().flex_col().gap(px(2.0)).children(rows))
    }

    /// 説明の印。押したときだけ説明を浮かせ、常時は出さない。
    pub(super) fn render_description_hint(
        &self,
        id: &'static str,
        description: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let open = self.open_hint == Some(id);
        let trigger = div()
            .id(gpui::SharedString::from(format!("settings-hint-{id}")))
            .debug_selector(move || format!("settings-hint-{id}"))
            .size(px(14.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .text_color(if open {
                colors.text_primary
            } else {
                colors.text_tertiary
            })
            .hover(move |style| style.text_color(colors.text_primary))
            .child(Icon::new(IconName::Info).size(px(12.0)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_choice = None;
                this.open_hint = if this.open_hint == Some(id) {
                    None
                } else {
                    Some(id)
                };
                cx.notify();
            }));
        Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
            .on_dismiss(cx.listener(move |this, _: &(), _, cx| {
                if this.open_hint == Some(id) {
                    this.open_hint = None;
                    cx.notify();
                }
            }))
            .when(open, |popup| {
                popup.content(
                    surface(SurfaceVariant::Popover, cx)
                        .max_w(px(260.0))
                        .p_3()
                        .text_size(tokens::typography::FONT_SM)
                        .text_color(colors.text_secondary)
                        .child(self.t(description)),
                )
            })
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

    /// 未保存の項目は、供給元が示す実行時の既定値を選択状態として見せる。
    pub(super) fn effective_value(
        &self,
        definition: &SettingDefinition,
        cx: &gpui::App,
    ) -> Option<SettingValue> {
        if let Some(value) = self.values.value(definition.key) {
            return Some(value.clone());
        }
        // 実行時の既定値を持つキーは、その機能が登録した供給元から取る。
        if let Some(value) =
            crate::features::settings_sources::SettingsSources::default_value(cx, definition.key)
        {
            return Some(value);
        }
        if definition.key == protocol_types::settings::TERMINAL_CARET_SHAPE {
            let default = protocol_types::settings::TerminalCaretShape::default();
            return Some(SettingValue::text(default.as_id()));
        }
        None
    }

    /// 候補は定義データが指す供給元から取る。項目固有の分岐はここだけに閉じる。
    pub(super) fn options(
        &self,
        definition: &SettingDefinition,
        cx: &mut Context<Self>,
    ) -> Vec<(SettingValue, String)> {
        let SettingControl::Choice(source) = &definition.control else {
            return Vec::new();
        };
        match source {
            OptionSource::Values(options) => options
                .iter()
                .map(|option| (option.value.clone(), self.option_label(option)))
                .collect(),
            OptionSource::Themes => theme::available(cx)
                .into_iter()
                .map(|(id, name)| (SettingValue::text(id.as_str()), name))
                .collect(),
            OptionSource::Locales => self
                .locale
                .available()
                .into_iter()
                .map(|(id, name)| (SettingValue::text(id.as_str()), name))
                .collect(),
            // 候補が実行時の状態に依存するキーは、機能が登録した供給元から取る。
            // 設定 UI は供給元の型を知らない。
            OptionSource::Provided => {
                crate::features::settings_sources::SettingsSources::options(cx, definition.key)
            }
        }
    }

    pub(super) fn option_label(&self, option: &SettingOption) -> String {
        match option.label {
            Some(Label::Key(key)) => self.t(key),
            Some(Label::Literal(text)) => text.to_owned(),
            None => value_text(&option.value),
        }
    }
}
