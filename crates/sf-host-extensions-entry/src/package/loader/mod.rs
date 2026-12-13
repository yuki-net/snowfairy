use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::archive::read_archive;
use super::manifest::{manifest_key_id, parse_manifest, verify_files};
use super::placement::{
    backup, backup_removal, lock_install, place, read_installed_file, remove_directory, stage,
    swap_path,
};
use super::*;

mod install;

impl ExtensionLoader {
    /// repository の registry と、この Host が提供する契約を使う。
    pub fn repository() -> Result<Self, SignatureError> {
        Ok(Self {
            keys: TrustedKeys::repository()?,
            contracts: HostContracts::current(),
            allow_unsigned_development: false,
        })
    }

    /// Host 管理者が明示した発行者鍵を、組み込みの信頼済み鍵に追加する。
    pub fn repository_with_additional_keys(raw: &[u8]) -> Result<Self, SignatureError> {
        let mut keys = TrustedKeys::repository()?;
        keys.add_registry(raw)?;
        Ok(Self {
            keys,
            contracts: HostContracts::current(),
            allow_unsigned_development: false,
        })
    }

    /// 信頼済み公開鍵と提供する契約を明示して作る。検証規則を確かめるテストが使う。
    pub fn new(keys: TrustedKeys, contracts: HostContracts) -> Self {
        Self {
            keys,
            contracts,
            allow_unsigned_development: false,
        }
    }

    /// 明示的なローカル開発時のみ署名のない package を許可する。
    /// 署名がある場合は開発時も必ず検証する。
    pub fn allow_unsigned_local_development(mut self) -> Self {
        self.allow_unsigned_development = true;
        self
    }

    /// 導入済み package の署名・目録・契約・各 file を再検証する。
    /// 旧版で manifest を保存していない package は再導入が必要。
    pub fn load_installed(
        &self,
        catalog: &mut ExtensionCatalog,
        id: &ExtensionPackageId,
    ) -> Result<VerifiedPackage, PackageError> {
        self.read_installed(catalog, id, true)
    }

    /// 署名と内容を検証して能力を表示する。実行互換性は付与しない。
    pub fn inspect_installed(
        &self,
        catalog: &mut ExtensionCatalog,
        id: &ExtensionPackageId,
    ) -> Result<VerifiedPackage, PackageError> {
        self.read_installed(catalog, id, false)
    }

    /// 表示用に読み取った package が現在の Host で実行可能かを照合する。
    pub fn is_compatible(&self, package: &VerifiedPackage) -> bool {
        self.contracts.check(&package.manifest.requires).is_ok()
    }

    fn read_installed(
        &self,
        catalog: &mut ExtensionCatalog,
        id: &ExtensionPackageId,
        require_compatible: bool,
    ) -> Result<VerifiedPackage, PackageError> {
        let _lock = lock_install(catalog.root())?;
        crate::journal::recover_locked(catalog)?;
        catalog.reload()?;
        let entry = catalog
            .get(id)
            .ok_or_else(|| PackageError::Malformed(format!("拡張が目録にありません: {id}")))?;
        if !entry.state.is_installed() {
            return Err(PackageError::Malformed(format!(
                "拡張が導入されていません: {id}"
            )));
        }
        let directory = catalog.installed_directory(id)?;
        let raw = read_installed_file(&directory, MANIFEST_NAME)?;
        let manifest = parse_manifest(&raw, &self.keys, self.allow_unsigned_development)?;
        if manifest.kind != PackageKind::Extension {
            return Err(PackageError::NotAnExtension(manifest.kind));
        }
        if &manifest.id != id || manifest.version != entry.version {
            return Err(PackageError::Malformed(
                "目録と manifest が一致しません".to_owned(),
            ));
        }
        if manifest.files.len() >= MAX_FILES {
            return Err(PackageError::Malformed(
                "package の file 数が上限を超えています".to_owned(),
            ));
        }
        if require_compatible {
            self.contracts
                .check(&manifest.requires)
                .map_err(|error| PackageError::Malformed(format!("拡張が非互換です: {error}")))?;
        }
        let mut total = raw.len() as u64;
        let mut files = BTreeMap::new();
        for file in &manifest.files {
            let bytes = read_installed_file(&directory, &file.path)?;
            total += bytes.len() as u64;
            if total > MAX_PACKAGE_BYTES {
                return Err(PackageError::Malformed(
                    "package の展開後の大きさが上限を超えています".to_owned(),
                ));
            }
            files.insert(file.path.clone(), bytes);
        }
        verify_files(&manifest, &files)?;
        // parse_manifest は key_id が存在すれば必ず署名を検証する。
        let signature_verified = serde_json::from_slice::<Value>(&raw)
            .map_err(|error| PackageError::Malformed(error.to_string()))?
            .get("key_id")
            .is_some();
        Ok(VerifiedPackage {
            verified_id: manifest.id.clone(),
            verified_capabilities: manifest.capabilities.clone(),
            manifest,
            files,
            manifest_digest: format!("{:x}", Sha256::digest(&raw)),
            signature_verified,
        })
    }
}
