use super::*;

pub(super) fn parse_capabilities(value: &Value) -> Result<Vec<PackageCapability>, PackageError> {
    let entries = value
        .as_array()
        .filter(|entries| entries.len() <= 64)
        .ok_or_else(|| {
            PackageError::Malformed("capabilities は 64 件以下の配列が必要です".into())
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

pub(super) fn parse_requirements(value: &Value) -> Result<Vec<ContractRequirement>, PackageError> {
    let array = value
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| PackageError::Malformed("requires が空".to_owned()))?;
    let mut requirements = Vec::with_capacity(array.len());
    for item in array {
        let object = item
            .as_object()
            .ok_or_else(|| PackageError::Malformed("requires の項目が object でない".to_owned()))?;
        reject_unknown_and_missing(object, &REQUIREMENT_FIELDS, &REQUIREMENT_FIELDS, "requires")?;
        let contract: crate::ContractId = serde_json::from_value(object["contract"].clone())
            .map_err(|error| PackageError::Malformed(format!("contract が不正: {error}")))?;
        let minimum = semver::Version::parse(
            object["minimum"]
                .as_str()
                .ok_or_else(|| PackageError::Malformed("minimum が文字列でない".to_owned()))?,
        )
        .map_err(|error| PackageError::Malformed(format!("minimum が version でない: {error}")))?;
        let maximum = semver::Version::parse(
            object["maximum"]
                .as_str()
                .ok_or_else(|| PackageError::Malformed("maximum が文字列でない".to_owned()))?,
        )
        .map_err(|error| PackageError::Malformed(format!("maximum が version でない: {error}")))?;
        let requirement = ContractRequirement::new(contract, minimum, maximum)
            .map_err(|_| PackageError::Malformed("requires の版の範囲が逆転している".to_owned()))?;
        requirements.push(requirement);
    }
    Ok(requirements)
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
