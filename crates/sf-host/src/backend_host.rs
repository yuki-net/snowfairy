use super::*;

impl BackendHost {
    /// 既定 Workspace へ接続する。
    pub fn connect(&self, root: &Path) -> Result<EmbeddedClient, BackendServiceError> {
        let workspace_id = self.register_workspace(root)?;
        self.connect_workspace(workspace_id)
    }

    pub(crate) fn connect_workspace(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<EmbeddedClient, BackendServiceError> {
        let sequence = self.inner.next_session.fetch_add(1, Ordering::Relaxed);
        let session_id =
            SessionId::try_new(format!("desktop-{sequence}")).expect("bounded session id");
        EmbeddedClient::connect(self.service(), session_id, workspace_id)
    }

    pub fn processes(&self) -> Arc<dyn sf_protocol::process::ProcessConnection> {
        BackendClient::from(self.clone()).processes()
    }
    /// Host が所有する Terminal。Desktop の in-process 接続とリモート接続で共有する。
    pub fn terminals(&self) -> Arc<dyn sf_protocol::terminal::TerminalBackend> {
        BackendClient::from(self.clone()).terminals()
    }

    pub(crate) fn terminals_service(&self) -> Arc<sf_host_local_terminal::TerminalService> {
        Arc::clone(&self.inner.terminals)
    }

    /// 登録済み Workspace の Host 上の root。Terminal の path 解決に使う。
    pub(crate) fn workspace_root(&self, workspace: &WorkspaceId) -> Option<PathBuf> {
        self.inner
            .workspaces
            .lock()
            .ok()?
            .iter()
            .find(|(_, id)| *id == workspace)
            .map(|(root, _)| root.clone())
    }

    /// 導入済み拡張の目録を宣言として返す。Host の state directory が正本。
    pub fn extensions(&self) -> Result<sf_protocol::wire::HostExtensionsListResponse, String> {
        let mut response = self.inner.extensions.list()?;
        let status = self.extension_host_status();
        let active = match &status {
            Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Running {
                active,
                ..
            }) => active.clone(),
            _ => Vec::new(),
        };
        for entry in &mut response.extensions {
            entry.active = if self.inner.extension_data_active.contains(&entry.id) {
                Some(true)
            } else if self.inner.extension_runtime_ids.contains(&entry.id) {
                match &status {
                    Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Starting) => None,
                    _ => Some(active.contains(&entry.id)),
                }
            } else {
                Some(false)
            };
        }
        response.contributions = self
            .inner
            .extension_contributions
            .iter()
            .filter(|item| item.available(&active))
            .map(|item| item.payload.clone())
            .collect();
        Ok(response)
    }

    /// 実行ターゲットの台帳と Workspace ごとの選択。ローカル実行と v2 拡張が提供する
    /// ターゲットを同じ操作で扱うための Host の入口。
    pub fn targets(&self) -> Arc<Mutex<TargetRouter>> {
        Arc::clone(&self.inner.targets)
    }

    /// 接続済み v2 拡張の独自メソッド宣言。`sf.ui` のアクション実行時に効果を参照する。
    pub fn v2_methods(&self) -> V2Methods {
        self.inner.v2_methods.clone()
    }

    /// コマンド実行の対応表。`workspace.targets.exec.*` の読み取り位置を保持する。
    pub(crate) fn exec_sessions(&self) -> Arc<Mutex<crate::extension_targets::ExecSessions>> {
        Arc::clone(&self.inner.exec_sessions)
    }

    /// `.snowfairy` package を読み込み、目録へ宣言を登録する。
    ///
    /// Host の管理操作であり、リモートの Client には公開しない。反映（有効な拡張の
    /// 読み込み）は入口の再起動で行う。
    pub fn install_extension(
        &self,
        package: &Path,
        enabled: bool,
    ) -> Result<sf_host_extensions_entry::InstallOutcome, String> {
        self.inner.extensions.install(package, enabled)
    }

    /// 拡張を有効化・無効化する。反映は入口の再起動で行う。
    pub fn set_extension_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> Result<Option<sf_host_extensions_entry::Registration>, String> {
        self.inner.extensions.set_enabled(id, enabled)
    }

    pub fn extension_capabilities(
        &self,
        id: &str,
    ) -> Result<sf_protocol::wire::HostExtensionCapabilitiesResponse, String> {
        self.inner.extensions.capabilities(id)
    }

    pub fn set_extension_capability(
        &self,
        request: &sf_protocol::wire::HostExtensionSetCapabilityRequest,
    ) -> Result<sf_protocol::wire::HostExtensionSetCapabilityResponse, String> {
        match request.capability.as_str() {
            "process.pty" if request.version == "1.0.0" => {
                #[cfg(windows)]
                self.inner.extension_pty.set_approval(
                    &request.id,
                    request.approved,
                    &request.manifest_digest,
                )?;
                #[cfg(not(windows))]
                {
                    if request.approved {
                        return Err("この Host は PTY 能力を提供していません".into());
                    }
                    let id = sf_host_extensions_entry::ExtensionPackageId::try_new(&request.id)
                        .map_err(|error| error.to_string())?;
                    let capability =
                        sf_host_extensions_entry::ContractId::try_new(&request.capability)
                            .map_err(|error| error.to_string())?;
                    self.inner.extensions.revoke_capability(&id, &capability)?;
                }
            }
            // package が宣言した能力は拡張単位で承認する。宣言の検証は
            // `set_capability_approval` が manifest と照合して行う。
            _ => self.inner.extensions.set_capability_approval(
                &request.id,
                &request.capability,
                &request.version,
                request.approved,
                &request.manifest_digest,
            )?,
        }
        Ok(sf_protocol::wire::HostExtensionSetCapabilityResponse {
            id: request.id.clone(),
            manifest_digest: request.manifest_digest.clone(),
            capability: request.capability.clone(),
            version: request.version.clone(),
            approved: request.approved,
        })
    }

    /// 導入済み package を取り除く。拡張データは残す。
    ///
    /// 同梱拡張（`bundled`）は `BUNDLED_EXTENSION` の code を含む error で拒否される（#463）。
    pub fn remove_extension(&self, id: &str) -> Result<(), String> {
        self.inner.extensions.remove(id)
    }
}
