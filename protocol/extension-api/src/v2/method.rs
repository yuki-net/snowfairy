//! メソッド名の名前空間と副作用属性。
//!
//! 名前空間は 2 つだけ持つ。`sf.*` は本体が定義する標準契約、`<拡張ID>.*` は
//! 拡張自身が生やす独自メソッドである。拡張が `sf.*` を名乗ると、本体の契約と
//! 拡張の実装を取り違えたまま接続が成立するため、起動時の宣言検証で拒否する。

use std::{collections::BTreeMap, error::Error, fmt};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::v2::HOST_NAMESPACE_PREFIX;

/// メソッド名の最大 byte 数。
pub const MAX_METHOD_BYTES: usize = 128;
/// 拡張 ID の最大 byte 数。`host/extensions-entry` の配置規則と揃える。
const MAX_EXTENSION_ID_BYTES: usize = 64;

/// メソッドの副作用。OpenRPC へは `x-snowfairy-effect` として載せる。
///
/// `read` は状態を変えない参照、`write` は可逆な変更、`destructive` は
/// 利用者の資産を失わせ得る変更である。UI は `destructive` の実行前に確認を挟む。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MethodEffect {
    Read,
    Write,
    Destructive,
}

impl MethodEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Destructive => "destructive",
        }
    }

    /// 実行前に利用者への確認を要するか。
    pub fn requires_confirmation(self) -> bool {
        matches!(self, Self::Destructive)
    }
}

/// 名前空間の持ち主。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MethodScope {
    /// 本体標準契約。`sf.*` だけを定義できる。
    Host,
    /// 拡張 ID。`<拡張ID>.*` だけを定義でき、`sf.*` は定義できない。
    Extension(String),
}

impl MethodScope {
    /// 拡張 ID から名前空間を作る。ID 自体が予約プレフィックスを名乗る場合は拒否する。
    pub fn extension(id: impl Into<String>) -> Result<Self, InvalidMethodName> {
        let id = id.into();
        if id.is_empty()
            || id.len() > MAX_EXTENSION_ID_BYTES
            || !id
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
            || id.ends_with('.')
            || id == "sf"
            || id.starts_with(HOST_NAMESPACE_PREFIX)
        {
            return Err(InvalidMethodName::ExtensionId);
        }
        Ok(Self::Extension(id))
    }

    /// この名前空間の持ち主が `name` を定義してよいか。
    pub fn allows(&self, name: &str) -> Result<(), InvalidMethodName> {
        validate_method_name(name)?;
        match self {
            // 本体が定義できるのは標準契約だけ。拡張の名前空間を本体側の表へ
            // 紛れ込ませない。
            Self::Host => {
                if name.starts_with(HOST_NAMESPACE_PREFIX) {
                    Ok(())
                } else {
                    Err(InvalidMethodName::ReservedNamespace)
                }
            }
            Self::Extension(id) => {
                if name.starts_with(HOST_NAMESPACE_PREFIX) {
                    return Err(InvalidMethodName::ReservedNamespace);
                }
                if !name.starts_with(&format!("{id}.")) {
                    return Err(InvalidMethodName::OutsideScope);
                }
                Ok(())
            }
        }
    }

    /// 本体が拡張へ呼び出せる名前か。拡張は本体標準契約（`sf.*`）を実装し、
    /// 自分の名前空間（`<拡張ID>.*`）の独自メソッドも持つ。どちらでもない名前は
    /// 呼び出し先が存在しないため拒否する。
    pub fn accepts_host_call(&self, name: &str) -> Result<(), InvalidMethodName> {
        validate_method_name(name)?;
        let Self::Extension(id) = self else {
            return Ok(());
        };
        if name.starts_with(HOST_NAMESPACE_PREFIX) || name.starts_with(&format!("{id}.")) {
            Ok(())
        } else {
            Err(InvalidMethodName::OutsideScope)
        }
    }
}

/// 1 メソッド分の契約。`params` と `result` は JSON Schema の object。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MethodSpec {
    pub name: String,
    pub effect: MethodEffect,
    pub params: Value,
    pub result: Value,
    pub summary: String,
}

impl MethodSpec {
    pub fn new(
        name: impl Into<String>,
        effect: MethodEffect,
        params: Value,
        result: Value,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            effect,
            params,
            result,
            summary: summary.into(),
        }
    }
}

/// 1 通知分の契約。応答を持たないため `result` は無い。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NotificationSpec {
    pub name: String,
    pub params: Value,
    pub summary: String,
}

impl NotificationSpec {
    pub fn new(name: impl Into<String>, params: Value, summary: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            params,
            summary: summary.into(),
        }
    }
}

/// 名前空間ごとに検証しながらメソッドを集める表。同名の再登録は拒否する。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MethodCatalog {
    methods: BTreeMap<String, MethodSpec>,
}

impl MethodCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// 名前空間の持ち主を検証してから登録する。
    pub fn insert(
        &mut self,
        scope: &MethodScope,
        spec: MethodSpec,
    ) -> Result<(), InvalidMethodName> {
        scope.allows(&spec.name)?;
        if self.methods.contains_key(&spec.name) {
            return Err(InvalidMethodName::Duplicate);
        }
        self.methods.insert(spec.name.clone(), spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&MethodSpec> {
        self.methods.get(name)
    }

    pub fn effect(&self, name: &str) -> Option<MethodEffect> {
        self.methods.get(name).map(|spec| spec.effect)
    }

    pub fn iter(&self) -> impl Iterator<Item = &MethodSpec> {
        self.methods.values()
    }

    pub fn len(&self) -> usize {
        self.methods.len()
    }

    pub fn is_empty(&self) -> bool {
        self.methods.is_empty()
    }
}

fn validate_method_name(name: &str) -> Result<(), InvalidMethodName> {
    if name.is_empty() {
        return Err(InvalidMethodName::Empty);
    }
    if name.len() > MAX_METHOD_BYTES {
        return Err(InvalidMethodName::TooLong);
    }
    if !name
        .bytes()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
        || name.starts_with('.')
        || name.ends_with('.')
        || name.contains("..")
    {
        return Err(InvalidMethodName::Malformed);
    }
    Ok(())
}

/// メソッド名・名前空間の検証結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidMethodName {
    /// 空。
    Empty,
    /// 長すぎる。
    TooLong,
    /// 使用できない文字、または区切りの位置が不正。
    Malformed,
    /// 拡張 ID が `sf` または `sf.` 配下で、本体の名前空間を名乗っている。
    ExtensionId,
    /// 拡張が予約プレフィックス `sf.*` のメソッドを定義しようとした。
    ReservedNamespace,
    /// 自分の名前空間（`<拡張ID>.`）の外を定義しようとした。
    OutsideScope,
    /// 同じ名前を二重に登録した。
    Duplicate,
}

impl fmt::Display for InvalidMethodName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Empty => "method name must not be empty",
            Self::TooLong => "method name is too long",
            Self::Malformed => {
                "method name must be lowercase ASCII (a-z, 0-9, '.', '-', '_') with no empty segment"
            }
            Self::ExtensionId => {
                "extension id must be lowercase ASCII without a trailing '.', and must not claim the reserved 'sf' namespace"
            }
            Self::ReservedNamespace => "the 'sf.' prefix is reserved for host-defined methods",
            Self::OutsideScope => {
                "an extension may only define methods inside its own '<id>.' namespace"
            }
            Self::Duplicate => "method is already declared",
        };
        formatter.write_str(message)
    }
}

impl Error for InvalidMethodName {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(name: &str, effect: MethodEffect) -> MethodSpec {
        MethodSpec::new(name, effect, json!({ "type": "object" }), json!({}), "test")
    }

    #[test]
    fn host_defines_only_the_sf_namespace() {
        let host = MethodScope::Host;
        assert!(host.allows("sf.lifecycle.init").is_ok());
        let mut catalog = MethodCatalog::new();
        catalog
            .insert(&host, spec("sf.target.list", MethodEffect::Read))
            .unwrap();
        assert_eq!(catalog.len(), 1);
        assert_eq!(catalog.effect("sf.target.list"), Some(MethodEffect::Read));
        // 本体の表でも名前の形は検証する。
        assert_eq!(
            catalog
                .insert(&host, spec("sf.Target", MethodEffect::Read))
                .unwrap_err(),
            InvalidMethodName::Malformed
        );
        // 本体は拡張の名前空間を自分の表へ入れられない。
        assert_eq!(
            host.allows("dev.example.run").unwrap_err(),
            InvalidMethodName::ReservedNamespace
        );
        assert_eq!(
            catalog
                .insert(&host, spec("dev.example.run", MethodEffect::Read))
                .unwrap_err(),
            InvalidMethodName::ReservedNamespace
        );
    }

    /// 拡張が `sf.*` を定義できると、本体の標準契約と取り違えたまま接続が成立する。
    #[test]
    fn extension_cannot_claim_the_reserved_prefix() {
        let scope = MethodScope::extension("dev.example").unwrap();
        assert_eq!(
            scope.allows("sf.target.list").unwrap_err(),
            InvalidMethodName::ReservedNamespace
        );
        let mut catalog = MethodCatalog::new();
        assert_eq!(
            catalog
                .insert(&scope, spec("sf.target.list", MethodEffect::Read))
                .unwrap_err(),
            InvalidMethodName::ReservedNamespace
        );
        assert!(catalog.is_empty());
    }

    #[test]
    fn extension_defines_methods_inside_its_own_namespace() {
        let scope = MethodScope::extension("dev.example").unwrap();
        assert!(scope.allows("dev.example.run").is_ok());
        assert!(scope.allows("dev.example.").is_err());
        assert_eq!(
            scope.allows("dev.other.run").unwrap_err(),
            InvalidMethodName::OutsideScope
        );
        // 前方一致だけでは別 ID を通してしまう。
        assert_eq!(
            scope.allows("dev.examplex.run").unwrap_err(),
            InvalidMethodName::OutsideScope
        );
    }

    #[test]
    fn extension_ids_cannot_be_the_reserved_namespace() {
        for id in ["", "sf", "sf.ext", "Dev.Example", "a.", "a/b", "a b"] {
            assert!(
                MethodScope::extension(id).is_err(),
                "must reject extension id {id:?}"
            );
        }
        assert!(MethodScope::extension("a".repeat(MAX_EXTENSION_ID_BYTES + 1)).is_err());
        assert!(MethodScope::extension("dev.example.git").is_ok());
        assert!(MethodScope::extension("snowfairy.git").is_ok());
    }

    /// 拡張は本体標準契約を実装し、自分の名前空間の独自メソッドも持つ。Host からの
    /// 呼び出しはそのどちらかに限る。
    #[test]
    fn host_calls_reach_the_standard_contract_and_the_extension_namespace() {
        let scope = MethodScope::extension("dev.example").unwrap();
        assert!(scope.accepts_host_call("sf.target.list").is_ok());
        assert!(scope.accepts_host_call("dev.example.run").is_ok());
        assert_eq!(
            scope.accepts_host_call("dev.other.run").unwrap_err(),
            InvalidMethodName::OutsideScope
        );
        // 本体が自分自身を呼ぶ場合は `sf.*` だけを扱う。
        assert!(
            MethodScope::Host
                .accepts_host_call("sf.target.ports")
                .is_ok()
        );
        assert!(
            MethodScope::Host
                .accepts_host_call("dev.example.run")
                .is_ok()
        );
    }

    #[test]
    fn duplicate_registration_is_rejected() {
        let scope = MethodScope::Host;
        let mut catalog = MethodCatalog::new();
        catalog
            .insert(&scope, spec("sf.target.list", MethodEffect::Read))
            .unwrap();
        assert_eq!(
            catalog
                .insert(&scope, spec("sf.target.list", MethodEffect::Write))
                .unwrap_err(),
            InvalidMethodName::Duplicate
        );
        assert_eq!(catalog.effect("sf.target.list"), Some(MethodEffect::Read));
    }

    #[test]
    fn destructive_methods_require_confirmation() {
        assert!(MethodEffect::Destructive.requires_confirmation());
        assert!(!MethodEffect::Write.requires_confirmation());
        assert!(!MethodEffect::Read.requires_confirmation());
        assert_eq!(MethodEffect::Read.as_str(), "read");
        assert_eq!(
            serde_json::to_string(&MethodEffect::Destructive).unwrap(),
            "\"destructive\""
        );
    }
}
