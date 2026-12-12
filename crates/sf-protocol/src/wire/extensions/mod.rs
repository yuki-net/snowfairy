use std::{error::Error, fmt};

use serde::{Deserialize, Serialize};

use crate::wire::EventSequence;

/// 拡張イベントの payload の上限。
///
/// 拡張が Host へ送る dispatch payload と同じ 64 KiB の予算を使う
/// （`extension-runtime` の `MAX_DISPATCH_BYTES` と同じ値）。
pub const MAX_EXTENSION_EVENT_PAYLOAD_BYTES: usize = 64 * 1024;

/// 拡張が発行する汎用イベントの payload。サイズ上限付きの不透明な JSON。
///
/// 構築と deserialization の両方で上限を検証するため、この型を経由した値は
/// 常に上限以下である。
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ExtensionEventPayload(serde_json::Value);

impl ExtensionEventPayload {
    pub fn try_new(value: serde_json::Value) -> Result<Self, ExtensionEventPayloadTooLarge> {
        let encoded = serde_json::to_vec(&value).map_err(|_| ExtensionEventPayloadTooLarge)?;
        if encoded.len() > MAX_EXTENSION_EVENT_PAYLOAD_BYTES {
            return Err(ExtensionEventPayloadTooLarge);
        }
        Ok(Self(value))
    }

    pub fn as_value(&self) -> &serde_json::Value {
        &self.0
    }

    pub fn into_value(self) -> serde_json::Value {
        self.0
    }
}

impl<'de> Deserialize<'de> for ExtensionEventPayload {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Self::try_new(serde_json::Value::deserialize(deserializer)?)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 拡張イベントの payload がサイズ上限を超えている。
pub struct ExtensionEventPayloadTooLarge;

impl fmt::Display for ExtensionEventPayloadTooLarge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "extension event payload exceeds {MAX_EXTENSION_EVENT_PAYLOAD_BYTES} bytes"
        )
    }
}

impl Error for ExtensionEventPayloadTooLarge {}

/// 拡張が発行した汎用イベントを、Workspace を購読する Session へ配信する。
///
/// `extension_id` は導入済み・有効化済みの拡張でなければならない。payload は
/// 不透明な JSON で、capability による内容の絞り込みは行わない。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostExtensionEventRequest {
    pub workspace_id: crate::wire::WorkspaceId,
    pub extension_id: String,
    pub topic: String,
    pub payload: ExtensionEventPayload,
}

/// `host.extensions.event` が受理され、event が発行されたことを示す。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostExtensionEventResponse {
    pub workspace_id: crate::wire::WorkspaceId,
    pub extension_id: String,
    pub topic: String,
    /// 発行された event の Workspace 内連番。
    pub event_sequence: EventSequence,
}

/// Host が持つ拡張の目録を要求する。
///
/// 拡張は Host 全体の資源であり Workspace に属さないため、`workspace_id` を持たない。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionsListRequest {}

/// 拡張の次回起動時の有効状態を変更する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionSetEnabledRequest {
    pub id: String,
    pub enabled: bool,
}

/// 要求を目録へ保存したことを示す。実行中の状態は変更しない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionSetEnabledResponse {
    pub id: String,
    pub enabled: bool,
}

/// 検証済み package が要求する能力と承認状態を取得する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionCapabilitiesRequest {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionCapability {
    pub id: String,
    pub version: String,
    pub approved: bool,
    pub supported: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionCapabilitiesResponse {
    pub id: String,
    /// 承認対象の検証済み manifest。更新後は再確認を要求する。
    pub manifest_digest: String,
    pub capabilities: Vec<HostExtensionCapability>,
}

/// ユーザーが指定した能力の承認だけを変更する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionSetCapabilityRequest {
    pub id: String,
    pub manifest_digest: String,
    pub capability: String,
    pub version: String,
    pub approved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionSetCapabilityResponse {
    pub id: String,
    pub manifest_digest: String,
    pub capability: String,
    pub version: String,
    pub approved: bool,
}

/// Host 全体の拡張操作権限で、起動時に検証済みの拡張に操作を送る。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostExtensionDispatchRequest {
    pub id: String,
    pub operation: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionDispatchResponse {
    pub id: String,
    pub operation: String,
    pub result: String,
}

/// 導入済み拡張 1 件の宣言。`enabled` は `installed` を含意する。
///
/// 状態は Host の正本をそのまま写した値であり、Client はこれを表示にだけ使い、
/// 保存済みの値を正本として扱わない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtension {
    /// package が宣言する ID。Host のデータ領域では directory 名になる。
    pub id: String,
    pub version: String,
    pub installed: bool,
    pub enabled: bool,
    /// 現在の稼働状態。旧 Host や起動中は不明。
    #[serde(default)]
    pub active: Option<bool>,
    /// package は読めたが、要求された契約と版を Host が満たさない。
    ///
    /// `installed` / `enabled` とは排他であり、このとき実体は置いていない。
    /// この field を書かない旧い Host の宣言は `false` として読む。
    #[serde(default)]
    pub incompatible: bool,
    /// Host に同梱された拡張。取り外し対象ではなく、ストアではバッジ表示だけを行う。
    ///
    /// この field を書かない旧い Host の宣言は `false` として読む。
    #[serde(default)]
    pub bundled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionsListResponse {
    pub extensions: Vec<HostExtension>,
    /// 起動時に検証され、現在利用できる拡張の静的宣言。
    #[serde(default)]
    pub contributions: Vec<HostExtensionContributions>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostExtensionContributions {
    /// Host が署名済み manifest から付与した提供元 ID。
    pub extension_id: String,
    pub declaration: crate::extension_ui::StaticContributions,
    /// 独立した版付き表示契約。旧クライアントはこの項目を無視する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<crate::extension_ui::StaticViews>,
    /// パネル外 UI の公開宣言。旧クライアントはこの項目を無視する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chrome: Option<crate::extension_ui::StaticChrome>,
}

#[cfg(test)]
mod tests;
