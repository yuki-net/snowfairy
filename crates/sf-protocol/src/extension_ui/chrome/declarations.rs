use super::*;

/// 1 コマンドの宣言。アイコンとラベルは必須で、空にできない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDeclaration {
    pub id: CommandId,
    pub label: MessageId,
    pub icon: IconId,
    #[serde(default)]
    pub category: Option<MessageId>,
    #[serde(default)]
    pub order: i32,
    /// 既定 Keymap のショートカット。表示は Keymap の解決結果を使う。
    #[serde(default)]
    pub shortcuts: Vec<String>,
    /// Command Palette に表示するか。Menu 専用コマンドを混ぜない。
    #[serde(default)]
    pub palette: bool,
    /// GPUI の専用 Action を持たず `InvokeCommand` で実行するか。
    #[serde(default)]
    pub invoke: bool,
}

impl CommandDeclaration {
    pub fn new(
        id: impl Into<CommandId>,
        label: impl Into<MessageId>,
        icon: impl Into<IconId>,
        order: i32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            category: None,
            order,
            shortcuts: Vec::new(),
            palette: false,
            invoke: false,
        }
    }

    pub fn shortcut(mut self, keystroke: impl Into<String>) -> Self {
        let keystroke = keystroke.into();
        if !keystroke.is_empty() && !self.shortcuts.contains(&keystroke) {
            self.shortcuts.push(keystroke);
        }
        self
    }

    pub fn palette(mut self) -> Self {
        self.palette = true;
        self
    }

    pub fn invoke(mut self) -> Self {
        self.invoke = true;
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.as_str().is_empty()
            || self.label.as_str().is_empty()
            || self.icon.as_str().is_empty()
        {
            return Err("コマンド宣言の ID・ラベル・アイコンは必須です".into());
        }
        Ok(())
    }
}

/// バーに置く項目。コマンドのアイコンとラベルは参照先から解決する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChromeItemDeclaration {
    pub id: String,
    pub source: ChromeSlotSource,
    pub surface: ChromeSurface,
    pub region: ChromeRegion,
    pub order: i32,
    pub visibility: ChromeItemVisibility,
}

impl<'de> Deserialize<'de> for ChromeItemDeclaration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Wire {
            id: String,
            #[serde(default)]
            source: Option<ChromeSlotSource>,
            /// Stage 1A の `command` だけを持つ旧形式。
            #[serde(default)]
            command: Option<CommandId>,
            surface: ChromeSurface,
            region: ChromeRegion,
            order: i32,
            #[serde(default)]
            visibility: ChromeItemVisibility,
        }

        let wire = Wire::deserialize(deserializer)?;
        let source = wire
            .source
            .or_else(|| wire.command.map(ChromeSlotSource::Command))
            .ok_or_else(|| {
                <D::Error as serde::de::Error>::custom(
                    "ChromeItemDeclaration には source か command が必要です",
                )
            })?;
        Ok(Self {
            id: wire.id,
            source,
            surface: wire.surface,
            region: wire.region,
            order: wire.order,
            visibility: wire.visibility,
        })
    }
}

/// 利用者が作成したショートカット。表示位置は [`ChromeSlotPlacement`] が持つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomShortcut {
    pub id: String,
    /// 参照先コマンドの翻訳キー。作成時の表示言語へ固定しない。
    pub label: MessageId,
    /// 拡張 View のようにコア Localizer では解決できない表示名。
    /// 作成時に解決した文字列を保持し、無ければ `label` をコアで解決する。
    #[serde(default)]
    pub resolved_label: Option<String>,
    pub command: CommandId,
    pub icon: IconId,
}

impl CustomShortcut {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() || self.label.as_str().is_empty() || self.command.as_str().is_empty()
        {
            return Err("カスタムショートカットの ID・ラベル・コマンドは必須です".into());
        }
        if self.icon.as_str().is_empty() {
            return Err("カスタムショートカットのアイコンは必須です".into());
        }
        Ok(())
    }
}
