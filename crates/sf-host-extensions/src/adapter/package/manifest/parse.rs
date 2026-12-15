use semver::VersionReq;

use super::*;
use crate::ContractId;

/// `extension.toml` を JSON の値へ写す。写せない値（小数・日時）は型の誤りとして拒否する。
///
/// manifest の形は TOML で書くが、署名の正規化は JSON を sort して区切りを詰める規則を
/// 共有する。ここで一度 JSON へ写すことで、署名検証と field の検証が同じ値を見る。
pub(super) fn decode(raw: &[u8]) -> Result<Value, PackageError> {
    let text = std::str::from_utf8(raw)
        .map_err(|_| PackageError::Malformed("manifest が UTF-8 でない".to_owned()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|error| PackageError::Malformed(format!("manifest が TOML でない: {error}")))?;
    to_json(toml::Value::Table(table)).ok_or_else(|| {
        PackageError::Malformed("manifest に JSON へ写せない値（小数・日時）がある".to_owned())
    })
}

fn to_json(value: toml::Value) -> Option<Value> {
    Some(match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => Value::Number(number.into()),
        toml::Value::Boolean(flag) => Value::Bool(flag),
        toml::Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(to_json)
                .collect::<Option<Vec<Value>>>()?,
        ),
        toml::Value::Table(table) => {
            let mut object = serde_json::Map::new();
            for (key, value) in table {
                object.insert(key, to_json(value)?);
            }
            Value::Object(object)
        }
        toml::Value::Float(_) | toml::Value::Datetime(_) => return None,
    })
}

/// manifest の `key_id` だけを読む。署名者の同一性を比べる呼び出し側が使う。
pub(crate) fn manifest_key_id(raw: &[u8]) -> Result<Option<String>, PackageError> {
    Ok(decode(raw)?
        .get("key_id")
        .and_then(Value::as_str)
        .map(str::to_owned))
}

pub(super) fn parse_capabilities(
    value: Option<&Value>,
) -> Result<Vec<PackageCapability>, PackageError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let entries = value
        .as_array()
        .filter(|entries| !entries.is_empty() && entries.len() <= 64)
        .ok_or_else(|| {
            PackageError::Malformed("capabilities は 1〜64 件の配列が必要です".into())
        })?;
    let mut capabilities = Vec::with_capacity(entries.len());
    for entry in entries {
        let object = entry
            .as_object()
            .ok_or_else(|| PackageError::Malformed("capability は object が必要です".into()))?;
        reject_unknown_and_missing(object, &["id", "version"], &["id", "version"], "capability")?;
        let id: crate::ContractId =
            serde_json::from_value(object["id"].clone()).map_err(|error| {
                PackageError::Malformed(format!("capability ID が不正です: {error}"))
            })?;
        let raw_version = object["version"]
            .as_str()
            .ok_or_else(|| PackageError::Malformed("capability version が不正です".into()))?;
        let version = semver::Version::parse(raw_version).map_err(|error| {
            PackageError::Malformed(format!("capability version が不正です: {error}"))
        })?;
        if version.to_string() != raw_version
            || !version.pre.is_empty()
            || !version.build.is_empty()
            || version.major == 0
        {
            return Err(PackageError::Malformed(
                "capability version は正式な SemVer が必要です".into(),
            ));
        }
        let capability = PackageCapability { id, version };
        if capabilities.contains(&capability) {
            return Err(PackageError::Malformed(
                "capability が重複しています".into(),
            ));
        }
        capabilities.push(capability);
    }
    Ok(capabilities)
}

/// `requires` の table を読む。キーは `snowfairy.` を省いた契約名、値は版の条件である。
pub(super) fn parse_requirements(value: &Value) -> Result<Vec<ContractRequirement>, PackageError> {
    let table = value
        .as_object()
        .filter(|items| !items.is_empty() && items.len() <= 64)
        .ok_or_else(|| {
            PackageError::Malformed("requires は 1〜64 件の table が必要です".to_owned())
        })?;
    let mut requirements = Vec::with_capacity(table.len());
    for (key, value) in table {
        // 共通プレフィックスは `snowfairy.` であり、キーでは省く。完全な契約 ID を
        // 書いた場合もそのまま受理する。
        let contract = ContractId::try_new(if key.starts_with("snowfairy.") {
            key.clone()
        } else {
            format!("snowfairy.{key}")
        })
        .map_err(|_| PackageError::Malformed(format!("requires の契約名が不正: {key}")))?;
        let text = value.as_str().ok_or_else(|| {
            PackageError::Malformed(format!("requires の版が文字列でない: {key}"))
        })?;
        let requirement = VersionReq::parse(text).map_err(|error| {
            PackageError::Malformed(format!("requires の版の条件が不正: {key}: {error}"))
        })?;
        requirements.push(ContractRequirement::new(contract, requirement));
    }
    Ok(requirements)
}

/// `localizations` の table 配列を読む。`target` を省略したものは本体の訳である。
pub(super) fn parse_localizations(
    value: Option<&Value>,
) -> Result<Vec<PackageLocalization>, PackageError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let array = value
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= 64)
        .ok_or_else(|| {
            PackageError::Malformed("localizations は 1〜64 件の配列が必要です".to_owned())
        })?;
    let mut localizations = Vec::with_capacity(array.len());
    let mut seen = BTreeMap::new();
    for item in array {
        let object = item.as_object().ok_or_else(|| {
            PackageError::Malformed("localizations の項目が table でない".to_owned())
        })?;
        reject_unknown_and_missing(
            object,
            &["locale", "path"],
            &LOCALIZATION_FIELDS,
            "localizations",
        )?;
        let locale = object["locale"]
            .as_str()
            .filter(|value| valid_locale(value))
            .ok_or_else(|| PackageError::Malformed("locale が不正です".to_owned()))?
            .to_owned();
        let path_value = object["path"].as_str().ok_or_else(|| {
            PackageError::Malformed("localizations の path が不正です".to_owned())
        })?;
        validate_member_path(path_value)?;
        let name = match object.get("name") {
            None => None,
            Some(value) => Some(
                value
                    .as_str()
                    .filter(|value| !value.is_empty() && value.len() <= 64)
                    .ok_or_else(|| {
                        PackageError::Malformed("localizations の name が不正です".to_owned())
                    })?
                    .to_owned(),
            ),
        };
        let target = match object.get("target") {
            None => None,
            Some(value) => {
                let target = value.as_str().ok_or_else(|| {
                    PackageError::Malformed("localizations の target が不正です".to_owned())
                })?;
                crate::ExtensionPackageId::try_new(target).map_err(|_| {
                    PackageError::Malformed(format!(
                        "localizations の target が拡張 ID でない: {target}"
                    ))
                })?;
                Some(target.to_owned())
            }
        };
        // 同じ翻訳先と言語の組を 2 回宣言すると、どちらを使うか決まらない。
        if seen
            .insert((target.clone().unwrap_or_default(), locale.clone()), ())
            .is_some()
        {
            return Err(PackageError::Malformed(format!(
                "localizations の target と言語が重複しています: {locale}"
            )));
        }
        localizations.push(PackageLocalization {
            locale,
            name,
            path: path_value.to_owned(),
            target,
        });
    }
    Ok(localizations)
}

/// 言語の識別子。`ja-JP` のような BCP 47 の短い形だけを受ける。
fn valid_locale(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        && !value.starts_with(['-', '_'])
        && !value.ends_with(['-', '_'])
}

pub(super) fn parse_files(value: &Value) -> Result<Vec<PackageFile>, PackageError> {
    let array = value
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| PackageError::Malformed("files が空".to_owned()))?;
    let mut files = Vec::with_capacity(array.len());
    let mut seen = BTreeMap::new();
    for item in array {
        let object = item
            .as_object()
            .ok_or_else(|| PackageError::Malformed("files の項目が object でない".to_owned()))?;
        reject_unknown_and_missing(object, &FILE_FIELDS, &FILE_FIELDS, "files")?;
        let path = object["path"]
            .as_str()
            .ok_or_else(|| PackageError::Malformed("path が文字列でない".to_owned()))?;
        validate_member_path(path)?;
        let sha256 = object["sha256"]
            .as_str()
            .filter(|digest| valid_sha256(digest))
            .ok_or_else(|| PackageError::Malformed(format!("sha256 が不正: {path}")))?;
        if seen.insert(path.to_owned(), ()).is_some() {
            return Err(PackageError::Malformed(format!(
                "同じ path を 2 回宣言している: {path}"
            )));
        }
        files.push(PackageFile {
            path: path.to_owned(),
            sha256: sha256.to_owned(),
        });
    }
    Ok(files)
}

pub(crate) fn verify_files(
    manifest: &PackageManifest,
    archive: &BTreeMap<String, Vec<u8>>,
) -> Result<(), PackageError> {
    let declared: BTreeMap<&str, ()> = manifest
        .files
        .iter()
        .map(|file| (file.path.as_str(), ()))
        .collect();
    for file in &manifest.files {
        let bytes = archive.get(&file.path).ok_or_else(|| {
            PackageError::Malformed(format!("宣言された file がない: {}", file.path))
        })?;
        if sha256_hex(bytes) != file.sha256 {
            return Err(PackageError::Malformed(format!(
                "SHA-256 が一致しない: {}",
                file.path
            )));
        }
    }
    // 宣言していない file を展開すると、manifest の署名が及ばない内容を置くことになる。
    for name in archive.keys() {
        if name == MANIFEST_NAME || declared.contains_key(name.as_str()) {
            continue;
        }
        return Err(PackageError::Malformed(format!(
            "宣言されていない file がある: {name}"
        )));
    }
    Ok(())
}

/// 検証済みの内容を一時 directory に書く。置き換えは [`swap`] で行う。
///
/// 一時 directory を導入済みの置き場所と同じ親に作るため、`rename` が同じ volume 内で
/// 完結する。
fn valid_sha256(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn reject_unknown_and_missing(
    object: &serde_json::Map<String, Value>,
    required: &[&str],
    allowed: &[&str],
    label: &str,
) -> Result<(), PackageError> {
    if let Some(unknown) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(PackageError::Malformed(format!(
            "{label} に未知の field: {unknown}"
        )));
    }
    if let Some(missing) = required.iter().find(|field| !object.contains_key(**field)) {
        return Err(PackageError::Malformed(format!(
            "{label} に field が足りない: {missing}"
        )));
    }
    Ok(())
}
