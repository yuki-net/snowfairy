//! `sf.lifecycle.*`。プロトコル版の交渉と Capability ごとの版宣言。
//!
//! v2 の版は 2 層で持つ。接続時の 1 層目が `protocolVersion`（`"2.0"`）で、
//! メッセージの形そのものの版である。2 層目が `capabilities` で、拡張が実装する
//! Capability（`sf.target` など）ごとの版を宣言する。機能ごとに版を持つことで、
//! 未対応の Capability だけを交渉から外せる。

use std::{collections::BTreeMap, error::Error, fmt};

use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use serde_json::Value;

use crate::v2::method::{MethodEffect, MethodSpec};
use crate::v2::{HOST_NAMESPACE_PREFIX, PROTOCOL_VERSION};

/// 初期化要求。応答は [`LifecycleInitResult`]。
pub const INIT_METHOD: &str = "sf.lifecycle.init";
/// 終了要求。応答を返してから拡張はプロセスを終了する。
pub const SHUTDOWN_METHOD: &str = "sf.lifecycle.shutdown";

/// `sf.lifecycle.init` の params。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LifecycleInitParams {
    /// 拡張が話すプロトコル版。`"2.0"` と一致しなければ接続しない。
    pub protocol_version: String,
}

impl LifecycleInitParams {
    pub fn new(protocol_version: impl Into<String>) -> Self {
        Self {
            protocol_version: protocol_version.into(),
        }
    }

    /// Host が受け付けられる版か。複数版を持つ Host は対応表を渡す。
    pub fn negotiate(&self, supported: &[&str]) -> Result<(), LifecycleError> {
        if supported.contains(&self.protocol_version.as_str()) {
            Ok(())
        } else {
            Err(LifecycleError::UnsupportedProtocol)
        }
    }
}

/// `sf.lifecycle.init` の result。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LifecycleInitResult {
    /// 交渉後のプロトコル版。
    pub protocol_version: String,
    /// 拡張 ID。独自メソッドの名前空間の所有者になる。
    pub extension_id: String,
    /// 実装する Capability とその版。
    #[serde(default)]
    pub capabilities: CapabilityVersions,
    /// 拡張が生やす独自メソッドの宣言。名前は `<拡張ID>.*` に限る。
    /// 宣言が無い拡張は標準契約だけを提供する。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<MethodSpec>,
}

impl LifecycleInitResult {
    pub fn new(extension_id: impl Into<String>, capabilities: CapabilityVersions) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION.to_owned(),
            extension_id: extension_id.into(),
            capabilities,
            methods: Vec::new(),
        }
    }

    /// 独自メソッドを宣言する。名前空間の検証は接続側が [`crate::v2::MethodScope`] で行う。
    pub fn with_methods(mut self, methods: Vec<MethodSpec>) -> Self {
        self.methods = methods;
        self
    }

    /// 交渉結果と Capability 宣言の整合を確かめる。`sf.target` を名乗る拡張は
    /// `sf.target.*` を実装している前提になるため、版の無い宣言を通さない。
    pub fn validate(&self) -> Result<(), LifecycleError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(LifecycleError::UnsupportedProtocol);
        }
        if self.extension_id.is_empty() {
            return Err(LifecycleError::ExtensionId);
        }
        Ok(())
    }
}

/// Capability 名 → 版。名前は本体の予約名前空間にだけ置ける。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct CapabilityVersions(BTreeMap<String, String>);

impl CapabilityVersions {
    /// 1 Capability の版の最大 byte 数。
    pub const MAX_VERSION_BYTES: usize = 32;

    pub fn new() -> Self {
        Self::default()
    }

    /// 名前と版を検証してから登録する。同じ Capability の再宣言は拒否する。
    pub fn insert(
        &mut self,
        name: impl Into<String>,
        version: impl Into<String>,
    ) -> Result<(), LifecycleError> {
        let name = name.into();
        let version = version.into();
        validate_capability_name(&name)?;
        validate_capability_version(&version)?;
        if self.0.contains_key(&name) {
            return Err(LifecycleError::DuplicateCapability);
        }
        self.0.insert(name, version);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// 拡張が `sf.target` を実装すると宣言しているか。
    pub fn implements_target(&self) -> bool {
        self.get("sf.target").is_some()
    }

    /// 拡張が `sf.ui` を実装すると宣言しているか。
    pub fn implements_ui(&self) -> bool {
        self.get("sf.ui").is_some()
    }

    /// 宣言済みの版を解決する。Host 側の要求版と一致しなければ接続しない。
    pub fn require(&self, name: &str, expected: &str) -> Result<(), LifecycleError> {
        match self.get(name) {
            Some(version) if version == expected => Ok(()),
            Some(_) => Err(LifecycleError::CapabilityVersion),
            None => Err(LifecycleError::MissingCapability),
        }
    }
}

impl<'de> Deserialize<'de> for CapabilityVersions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = BTreeMap::<String, String>::deserialize(deserializer)?;
        let mut versions = Self::new();
        for (name, version) in entries {
            versions.insert(name, version).map_err(D::Error::custom)?;
        }
        Ok(versions)
    }
}

/// Capability 名は本体の予約名前空間（`sf.*`）にだけ置ける。拡張の独自機能は
/// Capability ではなく `<拡張ID>.*` のメソッドとして宣言する。
fn validate_capability_name(name: &str) -> Result<(), LifecycleError> {
    let rest = name
        .strip_prefix(HOST_NAMESPACE_PREFIX)
        .ok_or(LifecycleError::CapabilityName)?;
    if rest.is_empty()
        || name.len() > 64
        || !rest
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
        || rest.starts_with('.')
        || rest.ends_with('.')
        || rest.contains("..")
    {
        return Err(LifecycleError::CapabilityName);
    }
    Ok(())
}

/// Capability の版は `major.minor` か `major.minor.patch` の数値だけ。
/// 数値以外を許すと Host 側で比較も表示もできない。
fn validate_capability_version(version: &str) -> Result<(), LifecycleError> {
    let segments: Vec<&str> = version.split('.').collect();
    if version.len() > CapabilityVersions::MAX_VERSION_BYTES
        || !(2..=3).contains(&segments.len())
        || segments
            .iter()
            .any(|segment| segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(LifecycleError::CapabilityVersion);
    }
    Ok(())
}

/// `sf.lifecycle.*` の OpenRPC 定義。Capability の版宣言はここで要求する。
pub fn lifecycle_methods() -> Vec<MethodSpec> {
    vec![
        MethodSpec::new(
            INIT_METHOD,
            MethodEffect::Write,
            serde_json::json!({
                "type": "object",
                "properties": {
                    "protocolVersion": { "type": "string" }
                },
                "required": ["protocolVersion"],
                "additionalProperties": false
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "protocolVersion": { "type": "string" },
                    "extensionId": { "type": "string" },
                    "capabilities": {
                        "type": "object",
                        "additionalProperties": { "type": "string" },
                        "propertyNames": { "pattern": "^sf\\.[a-z0-9._-]+$" }
                    },
                    "methods": {
                        "type": "array",
                        "items": { "type": "object" }
                    }
                },
                "required": ["protocolVersion", "extensionId", "capabilities"],
                "additionalProperties": false
            }),
            "プロトコル版を交渉し、実装する Capability の版を宣言する",
        ),
        MethodSpec::new(
            SHUTDOWN_METHOD,
            MethodEffect::Destructive,
            serde_json::json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            serde_json::json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            "保持している Target を回収して終了する",
        ),
    ]
}

/// 初期化要求を JSON から読む。形が合わない params は接続前に落とす。
pub fn parse_init_params(params: Option<&Value>) -> Result<LifecycleInitParams, LifecycleError> {
    let params = params.ok_or(LifecycleError::Params)?;
    serde_json::from_value(params.clone()).map_err(|_| LifecycleError::Params)
}

/// 初期化結果を JSON から読む。
pub fn parse_init_result(result: &Value) -> Result<LifecycleInitResult, LifecycleError> {
    let result: LifecycleInitResult =
        serde_json::from_value(result.clone()).map_err(|_| LifecycleError::Params)?;
    result.validate()?;
    Ok(result)
}

/// ライフサイクル交渉の失敗理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleError {
    /// `protocolVersion` が対応表に無い。
    UnsupportedProtocol,
    /// 拡張 ID が無い。
    ExtensionId,
    /// Capability 名が `sf.*` の形をしていない。
    CapabilityName,
    /// Capability の版が数値の `major.minor` 形式でない。
    CapabilityVersion,
    /// 同じ Capability を二重に宣言した。
    DuplicateCapability,
    /// 必要な Capability が宣言されていない。
    MissingCapability,
    /// params / result の形が契約と違う。
    Params,
}

impl fmt::Display for LifecycleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::UnsupportedProtocol => "unsupported protocolVersion",
            Self::ExtensionId => "invalid extensionId",
            Self::CapabilityName => "capability names must be in the reserved 'sf.' namespace",
            Self::CapabilityVersion => "capability versions must be numeric 'major.minor'",
            Self::DuplicateCapability => "capability is declared twice",
            Self::MissingCapability => "required capability is not declared",
            Self::Params => "params do not match the lifecycle contract",
        };
        formatter.write_str(message)
    }
}

impl Error for LifecycleError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn init_params_negotiate_the_protocol_version() {
        let params = LifecycleInitParams::new(PROTOCOL_VERSION);
        assert!(params.negotiate(&[PROTOCOL_VERSION]).is_ok());
        assert_eq!(
            LifecycleInitParams::new("1.0").negotiate(&[PROTOCOL_VERSION]),
            Err(LifecycleError::UnsupportedProtocol)
        );
        let parsed = parse_init_params(Some(&json!({ "protocolVersion": "2.0" }))).unwrap();
        assert_eq!(parsed, params);
        // camelCase 以外の綴りは受けない。
        assert_eq!(
            parse_init_params(Some(&json!({ "protocol_version": "2.0" }))).unwrap_err(),
            LifecycleError::Params
        );
        assert_eq!(parse_init_params(None).unwrap_err(), LifecycleError::Params);
    }

    #[test]
    fn capabilities_declare_versions_per_feature() {
        let mut versions = CapabilityVersions::new();
        versions.insert("sf.target", "1.0").unwrap();
        versions.insert("sf.ui", "1.0").unwrap();
        assert!(versions.implements_target());
        assert_eq!(versions.get("sf.ui"), Some("1.0"));
        assert!(versions.require("sf.target", "1.0").is_ok());
        assert_eq!(
            versions.require("sf.target", "2.0"),
            Err(LifecycleError::CapabilityVersion)
        );
        assert_eq!(
            versions.require("sf.git", "1.0"),
            Err(LifecycleError::MissingCapability)
        );
        assert_eq!(
            versions.insert("sf.target", "1.1"),
            Err(LifecycleError::DuplicateCapability)
        );
    }

    /// Capability は本体の標準契約に限る。拡張固有の機能はメソッド名前空間で表す。
    #[test]
    fn capability_names_stay_in_the_host_namespace() {
        let mut versions = CapabilityVersions::new();
        for name in [
            "target",
            "dev.example.target",
            "sf",
            "sf.",
            "sf..target",
            "sf.Target",
        ] {
            assert_eq!(
                versions.insert(name, "1.0"),
                Err(LifecycleError::CapabilityName),
                "must reject capability name {name:?}"
            );
        }
        assert!(versions.is_empty());
    }

    #[test]
    fn capability_versions_are_numeric() {
        let mut versions = CapabilityVersions::new();
        for version in ["", "1", "1.0.0.0", "1.x", "v1.0", "-1.0", "1.0-beta"] {
            assert_eq!(
                versions.insert("sf.target", version),
                Err(LifecycleError::CapabilityVersion),
                "must reject capability version {version:?}"
            );
        }
        assert!(versions.insert("sf.target", "1.0").is_ok());
        assert!(versions.insert("sf.ui", "1.2.3").is_ok());
    }

    #[test]
    fn init_result_round_trips_and_rejects_a_wrong_protocol_version() {
        let mut capabilities = CapabilityVersions::new();
        capabilities.insert("sf.target", "1.0").unwrap();
        let result = LifecycleInitResult::new("dev.example.sandbox", capabilities);
        let value = serde_json::to_value(&result).unwrap();
        assert_eq!(value["protocolVersion"], json!("2.0"));
        assert_eq!(value["extensionId"], json!("dev.example.sandbox"));
        assert_eq!(value["capabilities"]["sf.target"], json!("1.0"));
        assert_eq!(parse_init_result(&value).unwrap(), result);

        let mut wrong = value.clone();
        wrong["protocolVersion"] = json!("3.0");
        assert_eq!(
            parse_init_result(&wrong).unwrap_err(),
            LifecycleError::UnsupportedProtocol
        );
        // 未知の Capability 名は deserialize の時点で落とす。
        let mut broken = value.clone();
        broken["capabilities"] = json!({ "dev.example.target": "1.0" });
        assert_eq!(
            parse_init_result(&broken).unwrap_err(),
            LifecycleError::Params
        );
    }

    #[test]
    fn lifecycle_methods_are_declared_with_effects() {
        let methods = lifecycle_methods();
        assert_eq!(methods.len(), 2);
        let init = &methods[0];
        assert_eq!(init.name, INIT_METHOD);
        assert_eq!(init.effect, MethodEffect::Write);
        assert_eq!(init.params["required"], json!(["protocolVersion"]));
        assert_eq!(
            methods[1].effect,
            MethodEffect::Destructive,
            "shutdown discards running targets"
        );
    }
}
