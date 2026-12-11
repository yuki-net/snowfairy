//! v2 拡張の検出。有効化済み package の `v2.json` を読み、起動指定を集める。
//!
//! 署名検証は `loader.load_installed` が済ませた bytes だけを使い、実行ファイルの
//! path は package の外に出さない。1 件の失敗はその拡張の記録に残し、残りを続ける。

use super::*;
use crate::extension_v2::{SIDECAR_FILE, V2Launch, parse_sidecar};

impl HostExtensions {
    /// 有効化済みの導入 package から v2 の起動指定を集める。
    pub(crate) fn v2_launches(
        &self,
    ) -> (Vec<V2Launch>, std::collections::BTreeMap<String, String>) {
        let mut launches = Vec::new();
        let failures = std::collections::BTreeMap::new();
        let loader = match self.loader() {
            Ok(loader) => loader,
            // 読み込み自体ができない場合は startup_components 側が `host` として
            // 記録する。ここでは重複させない。
            Err(_) => return (launches, failures),
        };
        // 目録が無い・読めない Host は v2 拡張を持たない。
        let ready = match &self.catalog {
            Catalog::Ready(catalog) => catalog,
            Catalog::Absent | Catalog::Unreadable(_) => return (launches, failures),
        };
        let mut catalog = match ready.lock() {
            Ok(catalog) => catalog,
            Err(_) => return (launches, failures),
        };
        let ids: Vec<_> = catalog
            .entries()
            .filter(|entry| entry.state.is_installed() && entry.state.is_enabled())
            .map(|entry| entry.id.clone())
            .collect();
        let mut failures = failures;
        for id in ids {
            match self.v2_launch(&mut catalog, loader, &id) {
                Ok(Some(launch)) => launches.push(launch),
                Ok(None) => {}
                Err(error) => {
                    failures.insert(id.as_str().to_owned(), error);
                }
            }
        }
        (launches, failures)
    }

    /// 1 package の `v2.json` を検証済み bytes から読み、実行 path を解決する。
    /// v2 でない package は `Ok(None)`。
    fn v2_launch(
        &self,
        catalog: &mut sf_host_extensions_entry::ExtensionCatalog,
        loader: &sf_host_extensions_entry::ExtensionLoader,
        id: &sf_host_extensions_entry::ExtensionPackageId,
    ) -> Result<Option<V2Launch>, String> {
        let installed = catalog
            .installed_directory(id)
            .map_err(|_| "拡張の配置を解決できません".to_owned())?;
        // 署名検証の前に安い存在確認だけする。検証自体は loader が行う。
        match std::fs::read(installed.join(SIDECAR_FILE)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
            Ok(_) => {}
        }
        let package = loader
            .load_installed(catalog, id)
            .map_err(|error| error.to_string())?;
        let bytes = package
            .files
            .get(SIDECAR_FILE)
            .ok_or_else(|| "v2.json が manifest に宣言されていません".to_owned())?;
        let launch = parse_sidecar(id.as_str(), bytes)?;
        let executable = installed.join(&launch.executable);
        if !executable.is_file() {
            return Err("v2 拡張の実行ファイルがありません".to_owned());
        }
        Ok(Some(V2Launch {
            id: launch.id,
            executable,
            args: launch.args,
        }))
    }
}
