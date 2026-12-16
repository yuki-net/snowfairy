pub(super) use crate::adapter::extensions::*;
pub(super) use sf_host_extensions::{
    ExtensionEntry, ExtensionState, ExtensionVersion, MANIFEST_NAME, PACKAGE_SCHEMA,
};
#[cfg(windows)]
pub(super) use std::sync::Mutex;

#[cfg(windows)]
pub(super) static PTY_TEST_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn entry(id: &str, enabled: bool) -> ExtensionEntry {
    ExtensionEntry::new(
        ExtensionPackageId::try_new(id).unwrap(),
        ExtensionVersion::parse("0.1.0").unwrap(),
        ExtensionState::installed(enabled),
    )
}

/// manifest の `requires` を、`snowfairy.` を省いたキーと版の条件で組み立てる。
pub(crate) fn requires(entries: &[(&str, &str)]) -> serde_json::Value {
    let mut table = serde_json::Map::new();
    for (contract, requirement) in entries {
        table.insert(
            contract
                .strip_prefix("snowfairy.")
                .unwrap_or(contract)
                .to_owned(),
            serde_json::Value::String((*requirement).to_owned()),
        );
    }
    serde_json::Value::Object(table)
}

/// manifest を `extension.toml` として zip へ書く。
pub(crate) fn write_manifest(
    archive: &mut zip::ZipWriter<std::fs::File>,
    manifest: &serde_json::Value,
) {
    use std::io::Write as _;
    archive
        .start_file(MANIFEST_NAME, zip::write::SimpleFileOptions::default())
        .unwrap();
    archive
        .write_all(
            sf_host_extensions::manifest_text::encode(manifest)
                .unwrap()
                .as_slice(),
        )
        .unwrap();
}
