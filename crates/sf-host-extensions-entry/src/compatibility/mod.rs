//! 拡張が要求する契約と版の範囲を、Host が提供する版と突き合わせる。
//!
//! manifest は契約ごとに「この範囲の版で動く」と宣言し、Host は自分が提供する
//! 契約の版を持つ。1 つでも満たさなければ package を読み込まず、非互換として扱う。
//! 範囲は両端を含む（`minimum <= host <= maximum`）。

use std::{collections::BTreeMap, error::Error, fmt};

use semver::Version;
use serde::Deserialize;

/// Host が拡張へ提供する package 形式の契約。manifest・ファイル照合・配置の意味。
pub const EXTENSION_CONTRACT: &str = "snowfairy.extension";

/// Host が提供する [`EXTENSION_CONTRACT`] の版。
///
/// 契約の意味を変えるときはこの値を上げ、旧版しか知らない拡張を非互換にする。
pub const HOST_EXTENSION_CONTRACT_VERSION: (u64, u64, u64) = (1, 0, 0);

const MAX_CONTRACT_ID_BYTES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// manifest が要求する契約の識別子。
pub struct ContractId(String);

impl ContractId {
    pub fn try_new(value: impl Into<String>) -> Result<Self, InvalidContractId> {
        let value = value.into();
        if value.is_empty()
            || value.len() > MAX_CONTRACT_ID_BYTES
            || !value
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
            || value.starts_with('.')
            || value.ends_with('.')
        {
            return Err(InvalidContractId);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for ContractId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Self::try_new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for ContractId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 契約 ID が空・長すぎる・使えない文字を含む。
pub struct InvalidContractId;

impl fmt::Display for InvalidContractId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "contract ID must be 1 to {MAX_CONTRACT_ID_BYTES} lowercase ASCII bytes (a-z, 0-9, '.', '-', '_')"
        )
    }
}

impl Error for InvalidContractId {}

/// manifest が 1 つの契約に要求する版の範囲。両端を含む。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractRequirement {
    pub contract: ContractId,
    pub minimum: Version,
    pub maximum: Version,
}

impl ContractRequirement {
    pub fn new(
        contract: ContractId,
        minimum: Version,
        maximum: Version,
    ) -> Result<Self, InvalidContractRequirement> {
        // SemVer の precedence で比べる。`Version` の既定順序は build metadata も比べるため、
        // `1.0.0+b` から `1.0.0+a` のような範囲を逆転と誤判定する。
        if minimum.cmp_precedence(&maximum).is_gt() {
            return Err(InvalidContractRequirement);
        }
        Ok(Self {
            contract,
            minimum,
            maximum,
        })
    }

    fn contains(&self, provided: &Version) -> bool {
        // build metadata は兼容性に影響しない（SemVer の precedence）。`1.0.0+vendor` を
        // 要求する package を、Host の `1.0.0` と一致させる。
        self.minimum.cmp_precedence(provided).is_le()
            && provided.cmp_precedence(&self.maximum).is_le()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 要求する版の範囲が逆転している（`minimum > maximum`）。
pub struct InvalidContractRequirement;

impl fmt::Display for InvalidContractRequirement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("contract minimum version must not exceed maximum version")
    }
}

impl Error for InvalidContractRequirement {}

/// Host が提供する契約と版。読み込み時の照合にだけ使う。
#[derive(Clone, Debug)]
pub struct HostContracts {
    provided: BTreeMap<ContractId, Vec<Version>>,
}

impl Default for HostContracts {
    fn default() -> Self {
        Self::current()
    }
}

impl HostContracts {
    /// この Host が提供する契約。package 形式の契約だけを持つ。
    pub fn current() -> Self {
        let (major, minor, patch) = HOST_EXTENSION_CONTRACT_VERSION;
        let version = Version::new(major, minor, patch);
        Self::new([(
            ContractId::try_new(EXTENSION_CONTRACT).expect("valid contract id"),
            version,
        )])
    }

    /// 提供する契約を明示して作る。検証規則を確かめるテストが使う。
    pub fn new(provided: impl IntoIterator<Item = (ContractId, Version)>) -> Self {
        let mut contracts = BTreeMap::<ContractId, Vec<Version>>::new();
        for (contract, version) in provided {
            contracts.entry(contract).or_default().push(version);
        }
        Self {
            provided: contracts,
        }
    }

    /// Host が実際に提供可能な契約と版を追加する。
    pub fn add_version(&mut self, contract: ContractId, version: Version) {
        self.provided.entry(contract).or_default().push(version);
    }

    /// 要求された契約と版の範囲をすべて満たすか。
    pub fn check(&self, requirements: &[ContractRequirement]) -> Result<(), Incompatibility> {
        for requirement in requirements {
            self.resolve(requirement)?;
        }
        Ok(())
    }

    /// 範囲に入る提供版のうち、SemVer の優先順位が最も高い版を選ぶ。
    pub fn resolve(&self, requirement: &ContractRequirement) -> Result<&Version, Incompatibility> {
        let Some(provided) = self.provided.get(&requirement.contract) else {
            return Err(Incompatibility::UnprovidedContract {
                contract: requirement.contract.clone(),
            });
        };
        provided
            .iter()
            .filter(|version| requirement.contains(version))
            .max_by(|left, right| left.cmp_precedence(right))
            .ok_or_else(|| Incompatibility::out_of_range(requirement, provided))
    }
}

/// 互換照合に失敗した理由。読み込まない判断と、その理由の提示に使う。
///
/// `Version` をそのまま持つと error 型が大きくなり、`Result` の戻り値が膨らむ。
/// 版は表示にだけ使うため box して保持する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incompatibility {
    /// Host が提供していない契約を要求している。
    UnprovidedContract { contract: ContractId },
    /// Host の版が要求された範囲の外。
    VersionOutOfRange {
        contract: ContractId,
        minimum: Box<Version>,
        maximum: Box<Version>,
        provided: Vec<Version>,
    },
}

impl Incompatibility {
    fn out_of_range(requirement: &ContractRequirement, provided: &[Version]) -> Self {
        Self::VersionOutOfRange {
            contract: requirement.contract.clone(),
            minimum: Box::new(requirement.minimum.clone()),
            maximum: Box::new(requirement.maximum.clone()),
            provided: provided.to_vec(),
        }
    }
}

impl fmt::Display for Incompatibility {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnprovidedContract { contract } => {
                write!(
                    formatter,
                    "Host が提供しない契約を要求しています: {contract}"
                )
            }
            Self::VersionOutOfRange {
                contract,
                minimum,
                maximum,
                provided,
            } => write!(
                formatter,
                "契約 {contract} は {minimum} 以上 {maximum} 以下が必要ですが、Host の提供版は {} です",
                provided
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

impl Error for Incompatibility {}

#[cfg(test)]
mod tests;
