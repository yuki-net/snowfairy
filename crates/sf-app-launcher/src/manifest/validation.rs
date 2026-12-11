use super::*;

pub(crate) fn validate_version(version: &str) -> Result<()> {
    if version.contains("..") || !valid_version(version) {
        return Err(Error::new(format!("version の形式が不正: {version}")));
    }
    Ok(())
}

/// manifest schema v1 が許す version の形式。`tools/release/manifest.py` の
/// `VERSION_PATTERN` と同じ形だけを受け付ける。
fn valid_version(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == 0 {
        return false;
    }
    while index + 1 < bytes.len() && bytes[index] == b'.' && bytes[index + 1].is_ascii_digit() {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
    }
    while index < bytes.len() {
        if bytes[index] != b'.' && bytes[index] != b'-' {
            return false;
        }
        index += 1;
        let start = index;
        while index < bytes.len() && bytes[index].is_ascii_alphanumeric() {
            index += 1;
        }
        if index == start {
            return false;
        }
    }
    true
}

pub(crate) fn valid_platform(platform: &str) -> bool {
    !platform.is_empty()
        && platform.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        && platform.split(['.', '_', '-']).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

pub(crate) fn valid_sha256(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn valid_notes_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    if url.contains('\\') || url.contains("/..") {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty()
}

/// manifest と同じ directory に置いた file 名だけを許す。URL・絶対パス・`..` は拒否する。
pub(crate) fn validate_source(source: &str) -> Result<()> {
    if source.starts_with("https://") || source.starts_with("http://") {
        return Err(Error::new(format!(
            "schema v1 は URL の source に対応していません: {source}"
        )));
    }
    if source.starts_with('/')
        || source.contains('\\')
        || source.contains(':')
        || source.contains('/')
        || source
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::new(format!(
            "source が manifest の隣の file 名でない: {source}"
        )));
    }
    Ok(())
}

pub(crate) fn reject_unknown_and_missing(
    object: &serde_json::Map<String, Value>,
    fields: &[&str],
    label: &str,
) -> Result<()> {
    if let Some(unknown) = object.keys().find(|key| !fields.contains(&key.as_str())) {
        return Err(Error::new(format!("{label} に未知の field: {unknown}")));
    }
    if let Some(missing) = fields.iter().find(|field| !object.contains_key(**field)) {
        return Err(Error::new(format!(
            "{label} に field が足りない: {missing}"
        )));
    }
    Ok(())
}
