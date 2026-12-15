//! package の manifest と、検証済み package の値。

use std::collections::BTreeMap;

use crate::model::compatibility::ContractRequirement;
use crate::{ExtensionPackageId, ExtensionVersion};

use super::PackageError;

/// package の種別。`.sfext` は同じ zip 形式で、manifest のこの値だけが種別を決める。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageKind {
    /// 拡張 package。この crate が読み込む対象。
    Extension,
    /// 拡張ではない package。読み込みは別段階の責務であり、拡張としては扱わない。
    Host,
}

impl PackageKind {
    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "extension" => Some(Self::Extension),
            "host" => Some(Self::Host),
            _ => None,
        }
    }
}

/// manifest が宣言する 1 file。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageFile {
    pub path: String,
    pub sha256: String,
}

/// manifest が宣言する言語パック 1 件。
///
/// `target` を省略したものは、その拡張自身ではなく本体（`snowfairy.core`）の訳である。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageLocalization {
    pub locale: String,
    /// 言語の表示名。省略時は locale をそのまま見せる。
    pub name: Option<String>,
    /// 翻訳の Key-Value JSON。`files` に自動で含める。
    pub path: String,
    pub target: Option<String>,
}

/// 検証済み manifest。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageManifest {
    pub kind: PackageKind,
    pub id: ExtensionPackageId,
    pub version: ExtensionVersion,
    /// 目録と設定画面へ見せる表示名。
    pub name: String,
    pub requires: Vec<ContractRequirement>,
    /// 拡張が利用を希望する能力。宣言だけでは権限を与えない。
    pub capabilities: Vec<PackageCapability>,
    /// Host に同梱される package の宣言。取り外し対象でないことを目録へ写す。
    /// 省略時は false。
    pub bundled: bool,
    /// dispatch 操作の能力と resource の宣言。省略時は承認も予約もしない。
    pub dispatch: Option<PackageDispatchPolicy>,
    /// 拡張が同梱する言語パック。省略時は空。
    pub localizations: Vec<PackageLocalization>,
    pub files: Vec<PackageFile>,
}

impl PackageManifest {
    /// 契約を要求しているか。拡張の宣言は契約 ID の完全一致で分岐する。
    pub fn requires_contract(&self, contract: &str) -> bool {
        self.requires
            .iter()
            .any(|requirement| requirement.contract.as_str() == contract)
    }
}

/// dispatch 操作ごとの能力と、Host が実行前に予約する resource の宣言。
///
/// Host は操作名を解釈しない。宣言に無い操作は `default` を使い、`default` も
/// 無ければ承認を要求しない。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageDispatchPolicy {
    pub operations: BTreeMap<String, String>,
    pub payload_capabilities: Vec<PayloadCapability>,
    pub default: Option<String>,
    /// 実行前に Host が使用中を確認する resource。操作名 → payload の field 名。
    pub resource_fields: BTreeMap<String, String>,
    /// Remote の Session に `host.manage` まで要求する操作。絶対 path を返す操作を
    /// 拡張が宣言する。Host は操作名を知らない。
    pub manage_operations: Vec<String>,
}

/// payload の中身で要求能力が変わる操作の宣言。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayloadCapability {
    pub operation: String,
    /// payload の JSON pointer。`/request/action/action` のように `/` で区切る。
    pub pointer: String,
    /// pointer の値がこのいずれかなら `capability` を要求する。
    pub values: Vec<String>,
    pub capability: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageCapability {
    pub id: crate::ContractId,
    pub version: semver::Version,
}

/// 署名と内容を検証した導入済み package のスナップショット。
/// 実行側は検証後に path を読み直さず、この bytes を使用する。
#[derive(Debug)]
pub struct VerifiedPackage {
    pub manifest: PackageManifest,
    pub files: BTreeMap<String, Vec<u8>>,
    pub(super) manifest_digest: String,
    pub(super) verified_id: ExtensionPackageId,
    pub(super) verified_capabilities: Vec<PackageCapability>,
    pub(super) signature_verified: bool,
}

impl VerifiedPackage {
    /// 署名省略の開発用 package と、信頼済み鍵で署名検証した package を区別する。
    pub fn signature_verified(&self) -> bool {
        self.signature_verified
    }
    /// 署名とファイルを検証した manifest の digest。承認を正確な package に結び付ける。
    pub fn manifest_digest(&self) -> &str {
        &self.manifest_digest
    }

    pub(crate) fn verified_id(&self) -> &ExtensionPackageId {
        &self.verified_id
    }
    pub(crate) fn declares(&self, capability: &PackageCapability) -> bool {
        self.verified_capabilities.contains(capability)
    }
}

/// manifest が宣言した言語パック 1 件と、その中身。
///
/// `target` が `None` のものは、その拡張ではなく本体（`snowfairy.core`）の訳である。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLocalization {
    pub locale: String,
    pub name: Option<String>,
    pub target: Option<String>,
    messages: BTreeMap<String, String>,
}

impl VerifiedLocalization {
    pub fn messages(&self) -> &BTreeMap<String, String> {
        &self.messages
    }
}

/// 言語パック 1 file の上限。壊れた package で memory を使い切らない。
const MAX_LOCALIZATION_ENTRIES: usize = 4096;
const MAX_LOCALIZATION_VALUE_BYTES: usize = 4096;

impl VerifiedPackage {
    /// manifest が宣言した言語パックを読む。
    ///
    /// 翻訳は Key-Value の JSON であり、値は文字列だけを受理する。1 file でも読めなければ
    /// package 全体を失敗させる（一部の言語だけ黙って欠ける状態を作らない）。
    pub fn localizations(&self) -> Result<Vec<VerifiedLocalization>, PackageError> {
        let mut localizations = Vec::with_capacity(self.manifest.localizations.len());
        for declared in &self.manifest.localizations {
            let bytes = self.files.get(&declared.path).ok_or_else(|| {
                PackageError::Malformed(format!("言語パックの file がない: {}", declared.path))
            })?;
            let messages: BTreeMap<String, String> =
                serde_json::from_slice(bytes).map_err(|error| {
                    PackageError::Malformed(format!(
                        "言語パック {} が Key-Value の JSON でない: {error}",
                        declared.path
                    ))
                })?;
            if messages.is_empty() || messages.len() > MAX_LOCALIZATION_ENTRIES {
                return Err(PackageError::Malformed(format!(
                    "言語パック {} の項目数が範囲外です",
                    declared.path
                )));
            }
            if messages
                .values()
                .any(|value| value.is_empty() || value.len() > MAX_LOCALIZATION_VALUE_BYTES)
            {
                return Err(PackageError::Malformed(format!(
                    "言語パック {} の訳が空か大きすぎます",
                    declared.path
                )));
            }
            localizations.push(VerifiedLocalization {
                locale: declared.locale.clone(),
                name: declared.name.clone(),
                target: declared.target.clone(),
                messages,
            });
        }
        Ok(localizations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExtensionPackageId;

    fn package(localizations: Vec<PackageLocalization>, pack: &str) -> VerifiedPackage {
        let mut files = BTreeMap::new();
        files.insert("messages/ja.json".to_owned(), pack.as_bytes().to_vec());
        VerifiedPackage {
            manifest: PackageManifest {
                kind: PackageKind::Extension,
                id: ExtensionPackageId::try_new("dev.example.localized").unwrap(),
                version: ExtensionVersion::parse("0.1.0").unwrap(),
                name: "Localized".to_owned(),
                requires: Vec::new(),
                capabilities: Vec::new(),
                bundled: false,
                dispatch: None,
                localizations,
                files: Vec::new(),
            },
            files,
            manifest_digest: String::new(),
            verified_id: ExtensionPackageId::try_new("dev.example.localized").unwrap(),
            verified_capabilities: Vec::new(),
            signature_verified: false,
        }
    }

    fn declared(target: Option<&str>) -> PackageLocalization {
        PackageLocalization {
            locale: "ja-JP".to_owned(),
            name: Some("日本語".to_owned()),
            path: "messages/ja.json".to_owned(),
            target: target.map(str::to_owned),
        }
    }

    #[test]
    fn declared_language_packs_are_read_from_the_package() {
        let package = package(vec![declared(None)], r#"{"title":"タイトル"}"#);
        let packs = package.localizations().unwrap();
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].locale, "ja-JP");
        assert_eq!(packs[0].name.as_deref(), Some("日本語"));
        assert_eq!(packs[0].target, None);
        assert_eq!(packs[0].messages()["title"], "タイトル");
    }

    #[test]
    fn a_pack_that_is_not_key_value_json_or_empty_is_rejected() {
        for broken in [r#"{"title":1}"#, "{}", "[1]"] {
            let package = package(vec![declared(Some("snowfairy.terminal"))], broken);
            assert!(
                matches!(package.localizations(), Err(PackageError::Malformed(_))),
                "{broken}"
            );
        }
    }

    #[test]
    fn a_declared_pack_without_its_file_is_rejected() {
        let package = package(vec![declared(None)], "{}");
        let mut package = package;
        package.files.clear();
        assert!(matches!(
            package.localizations(),
            Err(PackageError::Malformed(_))
        ));
    }
}
