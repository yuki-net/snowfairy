use super::*;

impl SettingsFeature {
    /// 候補を持たない値を編集する。確定するまで保存しない。
    pub(in crate::view::features::settings) fn begin_text_edit(
        &mut self,
        key: SettingKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.as_ref().is_some_and(|edit| edit.key == key) {
            return;
        }
        // 未保存でも画面に出ている実効値をそのまま編集の出発点にする。
        let current = sf_protocol::settings::catalog()
            .definition(key)
            .and_then(|definition| self.effective_value(definition, cx))
            .map(|value| value_text(&value))
            .unwrap_or_default();
        let placeholder = self.t("settings.value.placeholder");
        let input = cx.new(|cx| {
            crate::view::components::SearchInput::input(
                &placeholder,
                crate::view::components::TextFieldSize::Sm,
                cx,
            )
        });
        input.update(cx, |input, cx| input.set_text(current.clone(), cx));
        crate::view::gpui_compat::focus(window, &input.read(cx).focus_handle(cx), cx);
        let subscription = cx.subscribe(&input, |this, _, event, cx| {
            let crate::view::components::SearchInputEvent::Changed(text) = event else {
                return;
            };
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

    pub(in crate::view::features::settings) fn commit_text_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        let kind = sf_protocol::settings::catalog()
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

    pub(in crate::view::features::settings) fn cancel_text_edit(&mut self, cx: &mut Context<Self>) {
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
        let source_changed = key == sf_protocol::settings::UPDATE_SOURCE
            && self.values.text(sf_protocol::settings::UPDATE_SOURCE) != value.as_text();
        let changes = if source_changed {
            Change::update(vec![
                (key, Some(value)),
                (sf_protocol::settings::UPDATE_SOURCE_LOCATION, None),
            ])
        } else {
            Change::set(key, value)
        };
        self.coordinator
            .update(cx, |coordinator, cx| coordinator.change(changes, cx));
    }

    /// 1項目は定義データだけで決まる。値の保存キーも定義から取る。
    ///
    /// コントロールは定義の [`SettingControl`] が決める。候補の数では変えない。
    /// 説明は常時出さず、見出しの印を押したときだけ浮かせる。
    pub(in crate::view::features::settings) fn render_field(
        &self,
        definition: &SettingDefinition,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let key = definition.key;
        let current = self.effective_value(definition, cx);
        if key == sf_protocol::settings::UI_ACCENT {
            let row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .children(theme::accent_swatches(cx).into_iter().map(
                    |(accent_id, _label, fill)| {
                        let selected = current
                            .as_ref()
                            .and_then(SettingValue::as_text)
                            .is_some_and(|current| current == accent_id);
                        let id = format!("settings-accent-{accent_id}");
                        let debug_id = id.clone();
                        let accent_for_click = accent_id.clone();
                        let on_select = cx.listener(move |this, _, _, cx| {
                            this.choose(
                                sf_protocol::settings::UI_ACCENT,
                                SettingValue::text(accent_for_click.clone()),
                                cx,
                            );
                        });
                        crate::view::components::swatch(
                            gpui::SharedString::from(id),
                            fill,
                            selected,
                            on_select,
                            cx,
                        )
                        .debug_selector(move || debug_id.clone())
                    },
                ));
            return form::field_row(form::field_label(self.t(definition.label), None, cx), row);
        }
        let control = match &definition.control {
            // チェックボックスは見出しと横並びにするため、行ごと別に組む。
            SettingControl::Toggle => {
                return self.render_toggle_row(definition, key, current.as_ref(), cx);
            }
            SettingControl::Choice(_) => {
                let options = self.options(definition, cx);
                self.render_choice(key, options, current.as_ref(), cx)
                    .into_any_element()
            }
            SettingControl::Input => self
                .render_value_field(key, current.as_ref(), cx)
                .into_any_element(),
            SettingControl::Range { min, max, step } => self
                .render_range(key, current.as_ref(), *min, *max, *step, cx)
                .into_any_element(),
        };
        let hint = definition.description.map(|description| {
            self.render_description_hint(key.as_str(), description, cx)
                .into_any_element()
        });
        form::field_row(
            form::field_label(self.t(definition.label), hint, cx),
            control,
        )
    }

    /// チェックボックスは行全体が当たり判定になり、説明はラベルの下に置く。
    pub(super) fn render_toggle_row(
        &self,
        definition: &SettingDefinition,
        key: SettingKey,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let checked = matches!(current, Some(SettingValue::Flag(true)));
        let id = format!("settings-toggle-{}", key.as_str());
        let debug_id = id.clone();
        let leading = definition.mark.and_then(|mark| {
            let provider = match mark {
                "antigravity" => sf_ui_kit::quota::QuotaProviderId::Antigravity,
                "claude" => sf_ui_kit::quota::QuotaProviderId::Claude,
                "opencode" => sf_ui_kit::quota::QuotaProviderId::OpenCode,
                "mistral" => sf_ui_kit::quota::QuotaProviderId::Mistral,
                _ => return None,
            };
            Some(sf_ui_kit::quota::quota_brand_mark(provider, false, 14.0, cx).into_any_element())
        });
        let on_click = cx.listener(move |this, _, _, cx| {
            this.choose(key, SettingValue::flag(!checked), cx);
        });
        div().w_full().pr(px(36.0)).child(
            form::checkbox_row(
                gpui::SharedString::from(id),
                form::CheckboxRowOptions {
                    checked,
                    align_top: true,
                    description: definition
                        .description
                        .map(|description| gpui::SharedString::from(self.t(description))),
                    leading,
                    ..form::CheckboxRowOptions::default()
                },
                self.t(definition.label),
                on_click,
                cx,
            )
            .debug_selector(move || debug_id.clone()),
        )
    }

    pub(super) fn render_range(
        &self,
        key: SettingKey,
        current: Option<&SettingValue>,
        min: i64,
        max: i64,
        step: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let value = match current {
            Some(SettingValue::Integer(value)) => *value,
            _ => min,
        };
        let entity = cx.entity();
        let on_change = move |value: i64, _: &mut Window, app: &mut gpui::App| {
            entity.update(app, |this, cx| {
                this.choose(key, SettingValue::integer(value), cx);
            });
        };
        let id = format!("settings-range-{}", key.as_str());
        let debug_id = id.clone();
        let slider = crate::view::components::range_field(
            gpui::SharedString::from(id),
            min,
            max,
            step,
            value,
            on_change,
            cx,
        )
        .debug_selector(move || debug_id.clone());
        div()
            .flex()
            .min_w(px(0.0))
            .items_center()
            .gap(tokens::spacing::SM)
            .child(slider)
            .child(
                div()
                    .w(px(28.0))
                    .flex_shrink_0()
                    .text_right()
                    .font_family("Cascadia Mono")
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .text_color(theme::colors(cx).text_secondary)
                    .child(value.to_string()),
            )
    }

    /// 値を直接入力する欄。編集中だけ枠をテーマ色にする。
    pub(super) fn render_value_field(
        &self,
        key: SettingKey,
        current: Option<&SettingValue>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let editing = self.editing.as_ref().filter(|edit| edit.key == key);
        let shown = match current {
            Some(SettingValue::Text(text)) if !text.is_empty() => text.clone(),
            Some(SettingValue::Integer(number)) => number.to_string(),
            Some(SettingValue::Flag(flag)) => flag.to_string(),
            _ => self.t("settings.value.unset"),
        };
        let mut field = form::control_frame(
            format!("settings-value-{}", key.as_str()),
            editing.is_some(),
            cx,
        );
        match editing {
            Some(edit) => {
                field = field.child(edit.input.clone()).on_key_down(cx.listener(
                    |this, event: &gpui::KeyDownEvent, _, cx| match event.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            this.commit_text_edit(cx);
                        }
                        "escape" => {
                            cx.stop_propagation();
                            this.cancel_text_edit(cx);
                        }
                        _ => {}
                    },
                ));
            }
            None => {
                field = field
                    .cursor_pointer()
                    .child(div().min_w(px(0.0)).truncate().child(shown))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.begin_text_edit(key, window, cx)
                    }));
            }
        }
        field
    }

    /// 説明の印。押したときだけ説明を浮かべ、常時は出さない。
    pub(in crate::view::features::settings) fn render_description_hint(
        &self,
        id: &'static str,
        description: &'static str,
        cx: &mut Context<Self>,
    ) -> sf_ui_kit::components::Popup {
        let open = self.open_hint == Some(id);
        form::info_hint(
            format!("settings-hint-{id}"),
            open,
            self.t(description),
            cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    if this.open_hint != Some(id) {
                        this.open_choice = None;
                        this.open_hint = Some(id);
                        cx.notify();
                    }
                } else if this.open_hint == Some(id) {
                    this.open_hint = None;
                    cx.notify();
                }
            }),
            cx.listener(move |this, _: &(), _, cx| {
                if this.open_hint == Some(id) {
                    this.open_hint = None;
                    cx.notify();
                }
            }),
            cx,
        )
    }
}
