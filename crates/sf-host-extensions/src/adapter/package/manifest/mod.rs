use super::archive::validate_member_path;
use super::*;

mod parse;

pub(super) use parse::*;

/// `extension.toml` を読み、field の形と署名を検証する。
///
/// TOML の table を JSON の値へ写してから検証する。署名は「`signature` を除いた値の
/// canonical JSON」に対する Ed25519 署名であり、正規化の規則はリリース署名
/// （`tools/release/manifest.py`）と共通のままである。
pub(super) fn parse_manifest(
    raw: &[u8],
    keys: &TrustedKeys,
    allow_unsigned: bool,
) -> Result<PackageManifest, PackageError> {
    let value = decode(raw)?;
    let object = value
        .as_object()
        .ok_or_else(|| PackageError::Malformed("manifest が table でない".to_owned()))?;
    let unsigned = !object.contains_key("key_id") && !object.contains_key("signature");
    let schema = object.get("schema").and_then(Value::as_i64);
    if schema != Some(PACKAGE_SCHEMA) {
        return Err(PackageError::Malformed(format!(
            "未対応の schema: {}",
            object.get("schema").unwrap_or(&Value::Null)
        )));
    }
    let required = if unsigned && allow_unsigned {
        MANIFEST_FIELDS[..7].to_vec()
    } else {
        MANIFEST_FIELDS.to_vec()
    };
    let mut allowed = required.clone();
    allowed.extend(OPTIONAL_MANIFEST_FIELDS);
    reject_unknown_and_missing(object, &required, &allowed, "manifest")?;
    if !unsigned || !allow_unsigned {
        let key_id = object["key_id"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| PackageError::Malformed("key_id が空".to_owned()))?;
        let signature = object["signature"]
            .as_str()
            .ok_or_else(|| PackageError::Malformed("signature が文字列でない".to_owned()))?;
        let mut payload = object.clone();
        payload.remove("signature");
        crate::adapter::signature::verify_signature(
            keys,
            key_id,
            signature,
            &Value::Object(payload),
        )
        .map_err(PackageError::Signature)?;
    }

    let kind = object["kind"]
        .as_str()
        .and_then(PackageKind::parse)
        .ok_or_else(|| PackageError::Malformed("kind が extension / host でない".to_owned()))?;
    let id: ExtensionPackageId = serde_json::from_value(object["id"].clone())
        .map_err(|error| PackageError::Malformed(format!("id が不正: {error}")))?;
    let version: ExtensionVersion = serde_json::from_value(object["version"].clone())
        .map_err(|error| PackageError::Malformed(format!("version が不正: {error}")))?;
    let name = object["name"]
        .as_str()
        .filter(|value| !value.is_empty() && value.len() <= 128)
        .ok_or_else(|| PackageError::Malformed("name は 1〜128 byte が必要です".to_owned()))?
        .to_owned();
    let requires = parse_requirements(&object["requires"])?;
    let capabilities = parse_capabilities(object.get("capabilities"))?;
    let bundled = match object.get("bundled") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(_) => {
            return Err(PackageError::Malformed("bundled は bool が必要です".into()));
        }
    };
    let dispatch = match object.get("dispatch") {
        None => None,
        Some(value) => Some(parse_dispatch(value)?),
    };
    let localizations = parse_localizations(object.get("localizations"))?;
    let files = parse_files(&object["files"])?;
    for localization in &localizations {
        if !files.iter().any(|file| file.path == localization.path) {
            return Err(PackageError::Malformed(format!(
                "言語パックが files にない: {}",
                localization.path
            )));
        }
    }
    Ok(PackageManifest {
        kind,
        id,
        version,
        name,
        requires,
        capabilities,
        bundled,
        dispatch,
        localizations,
        files,
    })
}

/// dispatch 操作ごとの能力と、Host が実行前に予約する resource の宣言。
fn parse_dispatch(value: &Value) -> Result<PackageDispatchPolicy, PackageError> {
    let object = value
        .as_object()
        .ok_or_else(|| PackageError::Malformed("dispatch は object が必要です".into()))?;
    let allowed = [
        "operations",
        "payload_capabilities",
        "default",
        "resource_fields",
        "manage_operations",
    ];
    reject_unknown_and_missing(object, &[], &allowed, "dispatch")?;
    let operation = |value: &Value, field: &str| -> Result<String, PackageError> {
        value
            .as_str()
            .filter(|value| valid_operation(value))
            .map(str::to_owned)
            .ok_or_else(|| PackageError::Malformed(format!("dispatch の {field} が不正です")))
    };
    let mut operations = BTreeMap::new();
    if let Some(entries) = object.get("operations") {
        let entries = entries
            .as_object()
            .filter(|entries| entries.len() <= 128)
            .ok_or_else(|| {
                PackageError::Malformed(
                    "dispatch.operations は 128 件以下の object が必要です".into(),
                )
            })?;
        for (key, value) in entries {
            if !valid_operation(key) {
                return Err(PackageError::Malformed(
                    "dispatch の操作名が不正です".into(),
                ));
            }
            let capability = value
                .as_str()
                .filter(|value| !value.is_empty())
                .ok_or_else(|| PackageError::Malformed("dispatch の能力 ID が不正です".into()))?;
            operations.insert(key.clone(), capability.to_owned());
        }
    }
    let mut payload_capabilities = Vec::new();
    if let Some(entries) = object.get("payload_capabilities") {
        let entries = entries
            .as_array()
            .filter(|entries| entries.len() <= 64)
            .ok_or_else(|| {
                PackageError::Malformed(
                    "dispatch.payload_capabilities は 64 件以下の配列が必要です".into(),
                )
            })?;
        for entry in entries {
            let entry = entry.as_object().ok_or_else(|| {
                PackageError::Malformed("payload_capability は object が必要です".into())
            })?;
            let fields = ["operation", "pointer", "values", "capability"];
            reject_unknown_and_missing(entry, &fields, &fields, "payload_capability")?;
            let pointer = entry["pointer"]
                .as_str()
                .filter(|value| value.starts_with('/') && value.len() <= 128)
                .ok_or_else(|| {
                    PackageError::Malformed("payload_capability の pointer が不正です".into())
                })?;
            let values = entry["values"]
                .as_array()
                .filter(|values| !values.is_empty() && values.len() <= 32)
                .ok_or_else(|| {
                    PackageError::Malformed("payload_capability の values が不正です".into())
                })?
                .iter()
                .map(|value| {
                    value.as_str().map(str::to_owned).ok_or_else(|| {
                        PackageError::Malformed("payload_capability の values が不正です".into())
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let capability = entry["capability"]
                .as_str()
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    PackageError::Malformed("payload_capability の能力 ID が不正です".into())
                })?;
            payload_capabilities.push(PayloadCapability {
                operation: operation(&entry["operation"], "operation")?,
                pointer: pointer.to_owned(),
                values,
                capability: capability.to_owned(),
            });
        }
    }
    let default = match object.get("default") {
        None => None,
        Some(value) => Some(
            value
                .as_str()
                .filter(|value| !value.is_empty())
                .ok_or_else(|| PackageError::Malformed("dispatch.default が不正です".into()))?
                .to_owned(),
        ),
    };
    let mut resource_fields = BTreeMap::new();
    if let Some(entries) = object.get("resource_fields") {
        let entries = entries
            .as_object()
            .filter(|entries| entries.len() <= 64)
            .ok_or_else(|| {
                PackageError::Malformed(
                    "dispatch.resource_fields は 64 件以下の object が必要です".into(),
                )
            })?;
        for (key, value) in entries {
            if !valid_operation(key) {
                return Err(PackageError::Malformed(
                    "dispatch の操作名が不正です".into(),
                ));
            }
            let field = value
                .as_str()
                .filter(|value| !value.is_empty() && value.len() <= 64)
                .ok_or_else(|| {
                    PackageError::Malformed("dispatch の resource field が不正です".into())
                })?;
            resource_fields.insert(key.clone(), field.to_owned());
        }
    }
    let mut manage_operations = Vec::new();
    if let Some(entries) = object.get("manage_operations") {
        let entries = entries
            .as_array()
            .filter(|entries| entries.len() <= 128)
            .ok_or_else(|| {
                PackageError::Malformed(
                    "dispatch.manage_operations は 128 件以下の配列が必要です".into(),
                )
            })?;
        for entry in entries {
            let name = operation(entry, "manage_operations")?;
            if manage_operations.contains(&name) {
                return Err(PackageError::Malformed(
                    "dispatch.manage_operations が重複しています".into(),
                ));
            }
            manage_operations.push(name);
        }
    }
    Ok(PackageDispatchPolicy {
        operations,
        payload_capabilities,
        default,
        resource_fields,
        manage_operations,
    })
}

/// 操作名は拡張が自由に決める。記号と長さだけを制限する。
fn valid_operation(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
}
