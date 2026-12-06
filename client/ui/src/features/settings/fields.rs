use super::*;
use crate::components::{Icon, IconName, ScrollAxis, scroll_viewport};
use crate::features::settings_coordinator::Change;
use client_ui_kit::components::{Popup, PopupPlacement, PopupScope, SurfaceVariant, surface};
use client_ui_kit::{theme, tokens};
use gpui::{Context, Focusable, Window, div, px};
use protocol_types::settings::{
    Label, OptionSource, SettingControl, SettingDefinition, SettingKey, SettingOption, SettingValue,
};

impl SettingsFeature {
    /// 候補を持たない値を編集する。確定するまで保存しない。
    fn begin_text_edit(&mut self, key: SettingKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.as_ref().is_some_and(|edit| edit.key == key) {
            return;
        }
        let current = self.values.text(key).unwrap_or_default().to_owned();
        let placeholder = self.t("settings.value.placeholder");
        let input = cx.new(|cx| crate::components::SearchInput::new(&placeholder, cx));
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
        if edit.draft.trim().is_empty() {
            self.coordinator
                .update(cx, |coordinator, cx| coordinator.clear(edit.key, cx));
        } else {
            self.choose(edit.key, SettingValue::text(edit.draft), cx);
        }
    }

    pub(super) fn cancel_text_edit(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }

    /// 編集中のテキスト項目の入力パネル。そのページの項目を編集中のときだけ表示する。
    pub(super) fn render_text_edit_panel(
        &self,
        page_id: &str,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let edit = self.editing.as_ref()?;
        let catalog = protocol_types::settings::catalog();
        if !catalog
            .settings_of(page_id)
            .any(|definition| definition.key == edit.key)
        {
            return None;
        }
        let input = edit.input.clone();
        let key = edit.key.as_str();
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded(px(8.0))
                .border_1()
                .border_color(theme::colors(cx).border_default)
                .bg(theme::colors(cx).background_tertiary)
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme::colors(cx).text_tertiary)
                        .child(self.t("settings.value.edit-description")),
                )
                .child(input)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "settings-text-save-{key}"
                                )))
                                .px_3()
                                .py_2()
                                .rounded(px(6.0))
                                .bg(theme::colors(cx).button_background_selected)
                                .text_size(px(12.0))
                                .text_color(theme::colors(cx).text_accent)
                                .child(self.t("settings.value.save"))
                                .on_click(cx.listener(|this, _, _, cx| this.commit_text_edit(cx))),
                        )
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "settings-text-cancel-{key}"
                                )))
                                .px_3()
                                .py_2()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(theme::colors(cx).border_default)
                                .text_size(px(12.0))
                                .text_color(theme::colors(cx).text_primary)
                                .child(self.t("settings.value.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| this.cancel_text_edit(cx))),
                        ),
                )
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key != "enter" {
                        return;
                    }
                    cx.stop_propagation();
                    this.commit_text_edit(cx);
                })),
        )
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
        let control = match &definition.control {
            SettingControl::Choice(_) => self
                .render_choice(key, definition, current.as_ref(), cx)
                .into_any_element(),
            SettingControl::Text => {
                let value_text = current
                    .as_ref()
                    .and_then(|value| value.as_text().map(ToOwned::to_owned))
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| self.t("settings.value.unset"));
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "settings-value-{}",
                                key.as_str()
                            )))
                            .flex_1()
                            .min_w(px(0.0))
                            .px_3()
                            .py_2()
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(theme::colors(cx).border_default)
                            .bg(theme::colors(cx).background_secondary)
                            .text_size(px(12.0))
                            .child(value_text),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "settings-edit-{}",
                                key.as_str()
                            )))
                            .px_3()
                            .py_2()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(theme::colors(cx).text_accent)
                            .child(self.t("settings.value.edit"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.begin_text_edit(key, window, cx)
                            })),
                    )
                    .into_any_element()
            }
        };
        div()
            .w_full()
            .flex()
            .items_start()
            .gap_4()
            .child(label)
            .child(div().flex_1().min_w(px(0.0)).child(control))
    }

    /// 選択中の値を出したボタンと、候補を浮かせるパネル。
    fn render_choice(
        &self,
        key: SettingKey,
        definition: &SettingDefinition,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let options = self.options(definition, cx);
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

    /// 候補の一覧。値の数で高さを決め、長い一覧だけスクロールさせる。
    fn render_choice_panel(
        &self,
        key: SettingKey,
        options: Vec<(SettingValue, String)>,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let height = px((options.len() as f32 * 30.0).clamp(30.0, 240.0));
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
            .min_w(px(220.0))
            .p_1()
            .child(div().h(height).child(scroll_viewport(
                gpui::SharedString::from(format!("settings-choices-{}", key.as_str())),
                ScrollAxis::Vertical,
                &self.choice_scroll,
                div().w_full().flex().flex_col().gap(px(2.0)).children(rows),
                cx,
            )))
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

    /// 候補のパネルを開閉する。開くたびに先頭から見せる。
    fn toggle_choice(&mut self, key: SettingKey, cx: &mut Context<Self>) {
        self.open_hint = None;
        self.open_choice = if self.open_choice == Some(key) {
            None
        } else {
            Some(key)
        };
        self.choice_scroll
            .handle()
            .set_offset(gpui::point(px(0.0), px(0.0)));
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
