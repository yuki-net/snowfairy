use super::*;

impl SettingsFeature {
    /// 未保存の項目は、供給元が示す実行時の既定値を選択状態として見せる。
    pub(in crate::view::features::settings) fn effective_value(
        &self,
        definition: &SettingDefinition,
        cx: &gpui::App,
    ) -> Option<SettingValue> {
        if let Some(value) = self.values.value(definition.key) {
            return Some(value.clone());
        }
        // 実行時の既定値を持つキーは、その機能が登録した供給元から取る。
        if let Some(value) = crate::view::features::settings_sources::SettingsSources::default_value(
            cx,
            definition.key,
        ) {
            return Some(value);
        }
        if definition.key == sf_protocol::settings::TERMINAL_CARET_SHAPE {
            let default = sf_protocol::settings::TerminalCaretShape::default();
            return Some(SettingValue::text(default.as_id()));
        }
        None
    }

    /// 候補は定義データが指す供給元から取る。項目固有の分岐はここだけに閉じる。
    pub(in crate::view::features::settings) fn options(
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
            OptionSource::Accents => theme::accent_presets(cx)
                .into_iter()
                .map(|(id, name)| (SettingValue::text(id), name))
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
                crate::view::features::settings_sources::SettingsSources::options(
                    cx,
                    definition.key,
                )
            }
        }
    }

    pub(in crate::view::features::settings) fn option_label(
        &self,
        option: &SettingOption,
    ) -> String {
        match option.label {
            Some(Label::Key(key)) => self.t(key),
            Some(Label::Literal(text)) => text.to_owned(),
            None => value_text(&option.value),
        }
    }
}
