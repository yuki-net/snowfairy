use super::*;

impl RemoteAuth {
    pub(crate) fn new(
        clock: impl Clock + Send + 'static,
        random: impl RandomSource + Send + 'static,
        config: AuthConfig,
        policy: AuthPolicy,
    ) -> Self {
        Self {
            clock: Box::new(clock),
            random: Box::new(random),
            config,
            policy,
            resolver: None,
            enabled: false,
            pairings: HashMap::new(),
            credentials: HashMap::new(),
            devices: HashMap::new(),
            sessions: HashMap::new(),
            persistence: None,
            _marker: PhantomData,
        }
    }

    /// 認証時に Workspace の既定値と存在確認を委譲する。
    pub fn set_workspace_resolver(&mut self, resolver: Arc<dyn WorkspaceResolver>) {
        self.resolver = Some(resolver);
    }

    /// 認証状態の保存先。設定時は認証処理から blocking worker 上で呼び出す。
    pub fn set_persistence(&mut self, persistence: Arc<dyn AuthPersistence>) {
        self.persistence = Some(persistence);
    }

    /// 呼出側は認証ロックを保持し、blocking worker で実行する。
    pub fn persist_state(&mut self) -> Result<(), AuthError> {
        if let Some(persistence) = &self.persistence
            && persistence
                .save(&self.export_credentials(), &self.export_devices())
                .is_err()
        {
            self.disable();
            return Err(AuthError::PersistenceUnavailable);
        }
        Ok(())
    }

    /// 接続先 Client へ提示する Host ID。
    pub fn host_id(&self) -> Option<String> {
        self.resolver
            .as_ref()
            .and_then(|resolver| resolver.host_id())
    }

    /// 接続先 Client へ提示する表示用の Host 名。
    pub fn host_name(&self) -> Option<String> {
        self.resolver
            .as_ref()
            .and_then(|resolver| resolver.host_name())
    }

    /// 現在の接続で提示する認証方式。
    pub fn methods(&self) -> Vec<AuthMethod> {
        vec![AuthMethod::PairingToken, AuthMethod::DeviceToken]
    }

    /// 接続直後に Client へ返す認証要件。
    pub fn auth_required(&self) -> AuthRequired {
        AuthRequired {
            methods: self.methods(),
            host_id: self.host_id(),
            host_name: self.host_name(),
        }
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// 新規・既存接続を停止する。PairingとSessionは破棄し、paired credentialは保持する。
    pub fn disable(&mut self) {
        self.enabled = false;
        self.pairings.clear();
        self.sessions.clear();
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

#[cfg(test)]
impl RemoteAuth {
    pub(crate) fn replace_clock(&mut self, clock: impl Clock + Send + 'static) {
        self.clock = Box::new(clock);
    }
}

impl RemoteAuth {
    pub(super) fn generate_id(&mut self) -> Result<CredentialId, RandomError> {
        let mut bytes = [0; 16];
        self.random.fill_bytes(&mut bytes)?;
        Ok(crate::model::credential::id_from_random_bytes(&bytes))
    }

    pub(super) fn generate_pairing_token(&mut self) -> Result<PairingToken, AuthError> {
        let mut secret = [0; SECRET_BYTES];
        self.random
            .fill_bytes(&mut secret)
            .map_err(AuthError::Random)?;
        Ok(PairingToken::from_secret_bytes(&mut secret))
    }
}
