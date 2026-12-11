use std::{
    collections::BTreeMap,
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{ExtensionPackageId, ExtensionState, ExtensionVersion, InvalidExtensionPackageId};

mod store;

/// 目録 file の schema。
///
/// 項目を増やすときは schema を上げる。version 2 は `incompatible` を、version 3 は
/// `bundled` を足したもので、省略時の意味（false）が決まっているため version 1・2
/// も読める。読めない目録を空として扱わず、未知の schema は拒否する。これにより、
/// 新しい項目を書けない旧い入口へ目録を渡しても、宣言を黙って失わない。
pub const CATALOG_SCHEMA: u32 = 3;

/// 読める目録 schema。新しい順に並べる。
const READABLE_SCHEMAS: [u32; 3] = [3, 2, 1];

const CATALOG_FILE: &str = "catalog.json";
const LOCK_FILE: &str = "catalog.json.lock";
const INSTALLED_DIR: &str = "installed";
const DATA_DIR: &str = "data";

/// 目録に載る 1 件。package の実体とデータの置き場所は `id` から決まる。
///
/// 保存形式は `id` / `version` に `installed` / `enabled` / `incompatible` / `bundled` を
/// 並べた平坦な object とする。`incompatible` は互換照合に失敗した package を、
/// `bundled` は Host 同梱 package として導入された宣言を表し、どちらも導入前の
/// 目録を読めるよう省略時は `false` とみなす。
/// 読むときに未知の field と `enabled` かつ未導入の組み合わせを拒否する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExtensionEntry {
    pub id: ExtensionPackageId,
    pub version: ExtensionVersion,
    #[serde(flatten)]
    pub state: ExtensionState,
    pub bundled: bool,
}

impl ExtensionEntry {
    pub fn new(id: ExtensionPackageId, version: ExtensionVersion, state: ExtensionState) -> Self {
        Self {
            id,
            version,
            state,
            bundled: false,
        }
    }

    /// 同梱 package として導入する宣言。
    pub fn bundled(
        id: ExtensionPackageId,
        version: ExtensionVersion,
        state: ExtensionState,
    ) -> Self {
        Self::new(id, version, state).with_bundled(true)
    }

    /// `bundled` の印だけを変える。状態遷移では印を引き継ぐ。
    pub const fn with_bundled(mut self, bundled: bool) -> Self {
        self.bundled = bundled;
        self
    }
}

impl<'de> Deserialize<'de> for ExtensionEntry {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Repr {
            id: ExtensionPackageId,
            version: ExtensionVersion,
            installed: bool,
            enabled: bool,
            #[serde(default)]
            incompatible: bool,
            #[serde(default)]
            bundled: bool,
        }

        let repr = Repr::deserialize(deserializer)?;
        let state = ExtensionState::from_parts(repr.installed, repr.enabled, repr.incompatible)
            .ok_or_else(|| serde::de::Error::custom("未導入の拡張を有効にはできません"))?;
        Ok(Self {
            id: repr.id,
            version: repr.version,
            state,
            bundled: repr.bundled,
        })
    }
}

/// `catalog.json` の保存形式。`extensions` は `id` の順に並べる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogDocument {
    pub schema: u32,
    pub extensions: Vec<ExtensionEntry>,
}

/// 登録の結果。同じ宣言の再登録は `Unchanged` になり、file を書き換えない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    Created,
    Updated,
    Unchanged,
}

/// 目録の読み書きと、package・データの置き場所の解決。
///
/// ```text
/// <host state>/extensions/
///   catalog.json            目録（宣言の正本）
///   installed/<id>/         導入済み package の展開先（読み込みは別段階）
///   data/<id>/              拡張データの正本
/// ```
pub struct ExtensionCatalog {
    root: PathBuf,
    entries: BTreeMap<ExtensionPackageId, ExtensionEntry>,
}

/// `id` を directory 名として結合する。`ExtensionPackageId` は配置に使える文字だけを
/// 許すため、ここでの再検査は将来 ID の規則が緩んだ場合の防御になる。
fn directory_under(root: PathBuf, id: &str) -> Result<PathBuf, InvalidExtensionPackageId> {
    ExtensionPackageId::try_new(id).map_err(|_| InvalidExtensionPackageId)?;
    Ok(root.join(id))
}

fn catalog_path(root: &Path) -> PathBuf {
    root.join(CATALOG_FILE)
}

fn load_entries(
    root: &Path,
) -> Result<BTreeMap<ExtensionPackageId, ExtensionEntry>, ExtensionCatalogError> {
    let bytes = match fs::read(catalog_path(root)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(ExtensionCatalogError::Io(error)),
    };
    let document: CatalogDocument =
        serde_json::from_slice(&bytes).map_err(ExtensionCatalogError::Invalid)?;
    if !READABLE_SCHEMAS.contains(&document.schema) {
        return Err(ExtensionCatalogError::UnsupportedSchema(document.schema));
    }
    // ID の検証は目録全体に掛かる。保存済みの ID が現在の規則（末尾 `.`・Windows
    // 予約デバイス名など）に合わない場合、その項目だけを黙って捨てずに目録全体を
    // 読めないものとして扱う。宣言を無言で失わないため。file は上書きしないので、
    // 規則に合う形へ直すか退避するまで元の値は残る。
    let mut entries = BTreeMap::new();
    for entry in document.extensions {
        if entries.insert(entry.id.clone(), entry).is_some() {
            return Err(ExtensionCatalogError::InvalidEntry);
        }
    }
    Ok(entries)
}

/// 目録を原子的に置き換える。書き込み途中の値を読ませない。
fn write_entries(
    root: &Path,
    entries: &BTreeMap<ExtensionPackageId, ExtensionEntry>,
) -> Result<(), ExtensionCatalogError> {
    let document = CatalogDocument {
        schema: CATALOG_SCHEMA,
        extensions: entries.values().cloned().collect(),
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(ExtensionCatalogError::Invalid)?;
    let mut temporary = tempfile::NamedTempFile::new_in(root).map_err(ExtensionCatalogError::Io)?;
    {
        use io::Write;
        temporary
            .write_all(&bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(ExtensionCatalogError::Io)?;
    }
    temporary
        .persist(catalog_path(root))
        .map_err(|error| ExtensionCatalogError::Io(error.error))?;
    Ok(())
}

/// 目録の読み書きを直列化する。同じ state directory を使う 2 つの入口が
/// 互いの宣言を失わないようにするためだけの排他。
struct ExclusiveFile(fs::File);

impl ExclusiveFile {
    fn acquire(path: &Path) -> Result<Self, ExtensionCatalogError> {
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(ExtensionCatalogError::Io)?;
        file.lock().map_err(ExtensionCatalogError::Io)?;
        Ok(Self(file))
    }
}

impl Drop for ExclusiveFile {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[derive(Debug)]
/// 目録の読み書きに失敗した。`Invalid` は JSON、`UnsupportedSchema` は版の不一致。
pub enum ExtensionCatalogError {
    Io(io::Error),
    Invalid(serde_json::Error),
    UnsupportedSchema(u32),
    InvalidEntry,
}

impl fmt::Display for ExtensionCatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "拡張の目録を読み書きできません: {error}"),
            Self::Invalid(error) => write!(formatter, "拡張の目録が不正です: {error}"),
            Self::UnsupportedSchema(schema) => {
                write!(formatter, "未対応の拡張目録 schema です: {schema}")
            }
            Self::InvalidEntry => formatter.write_str("拡張の目録に不正な項目があります"),
        }
    }
}

impl std::error::Error for ExtensionCatalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Invalid(error) => Some(error),
            Self::UnsupportedSchema(_) | Self::InvalidEntry => None,
        }
    }
}

#[cfg(test)]
mod tests;
