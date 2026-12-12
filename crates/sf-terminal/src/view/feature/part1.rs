impl TerminalFeature {
    /// より新しい版だけを画面へ適用する。古い action / 取り込みの結果で上書きしない。
    /// 端末一覧と優先権を同じ版で投影する。古い版なら両方とも捨てる。
    fn apply_projection(
        &mut self,
        version: u64,
        terminals: Vec<sf_protocol::terminal::TerminalSnapshot>,
        owners: HashMap<String, Option<String>>,
    ) {
        if version < self.projected {
            return;
        }
        #[cfg(test)]
        {
            self.projections += 1;
        }
        self.projected = version;
        self.terminals = terminals;
        self.owners = owners;
    }
    pub fn summaries(&self) -> Vec<sf_protocol::terminal::TerminalSnapshot> {
        self.terminals.clone()
    }
    pub(crate) fn persistence_summaries(&self) -> Vec<RestoredTerminal> {
        self.terminals
            .iter()
            .map(|terminal| RestoredTerminal {
                id: Some(terminal.id.clone()),
                cwd: terminal.cwd.clone(),
                status: terminal.status,
                columns: terminal.screen.size.columns,
                rows: terminal.screen.size.rows,
            })
            .collect()
    }
    pub(crate) fn persistence_owner(&self) -> Option<ConversationId> {
        (self.requests.pending_actions == 0 && !self.requests.context_unavailable)
            .then(|| self.conversation.clone())
    }
    /// テスト用: 指定 Task と root に一致し、参照先が実在する場合だけ保存先を返す。
    #[cfg(test)]
    pub(crate) fn persistence_owner_for(
        &self,
        task: &ConversationId,
        root: Option<&std::path::Path>,
    ) -> Option<ConversationId> {
        self.persistence_owner().filter(|owner| {
            owner == task
                && self.root.as_deref() == root
                && self
                    .bound_resource
                    .as_ref()
                    .is_none_or(|id| self.terminals.iter().any(|terminal| &terminal.id == id))
        })
    }

    /// タブの参照先 Resource を固定する。復元時と開始時に使う。
    #[cfg(test)]
    pub(crate) fn bind_resource(&mut self, resource: Option<sf_protocol::terminal::TerminalId>) {
        self.bound_resource = resource;
    }

    /// タブの参照先が無くなったとき、固定参照とそれに基づく自動起動の判断を捨てる。
    ///
    /// 固定参照が残っていると `ensure_auto_start` が「既存 Terminal への再アタッチ」と
    /// みなして起動を拒否するため、参照先が無いと確定した時点で解除する。
    /// 参照が元から無い場合は状態を変えない。
    #[cfg(test)]
    pub(crate) fn release_resource(&mut self) {
        if self.bound_resource.take().is_some() {
            // 参照先を前提にした判定を取り消し、表示中のタブで改めて判定できるようにする。
            self.auto_start = AutoStart::Idle;
            self.pending_auto_start = self.tab_visible;
        }
    }

    /// タブが参照するHost Terminalへ接続する。見つからない場合も新しいshellは開始しない。
    pub(crate) fn show_resource(
        &mut self,
        resource: sf_protocol::terminal::TerminalId,
        cx: &mut gpui::Context<Self>,
    ) {
        if self.bound_resource.as_ref() == Some(&resource) {
            return;
        }
        self.bound_resource = Some(resource.clone());
        // 選択範囲は画面のセル位置を指す。別の Terminal を表示したら解除する。
        self.selection = None;
        self.selecting = false;
        // 起動直後の `Started` は同じ Terminal を参照する。既に手元にあるなら
        // 再アタッチせず、そのまま表示対象へ切り替える。
        if self
            .terminals
            .iter()
            .any(|terminal| terminal.id == resource)
        {
            self.selected = Some(resource);
            cx.notify();
            return;
        }
        self.attach(resource, cx);
    }
    /// タブ1つ分の実体を作る。
    ///
    /// タブは1セッションを持つ。Host の変更通知は機能側の Lifecycle が1本だけ
    /// 購読して全タブへ配るため、ここでは購読しない。
    pub(crate) fn new(
        session: TerminalSession,
        root: Option<PathBuf>,
        conversation: ConversationId,
        settings_catalog: std::rc::Rc<std::cell::RefCell<super::TerminalProfileCatalog>>,
        extension_settings: Option<sf_workspace::client_state::ExtensionContributionSession>,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        let terminals = session.terminals().to_vec();
        let coordinator = sf_workspace::runtime::settings_coordinator::SettingsCoordinator::try_shared(cx);
        let values = extension_settings
            .as_ref()
            .and_then(|session| session.resolved())
            .or_else(|| {
                coordinator
                    .as_ref()
                    .map(|coordinator| coordinator.read(cx).values.clone())
            });
        let font_family: gpui::SharedString = values
            .as_ref()
            .and_then(terminal_font_family)
            .unwrap_or_else(|| super::default_font_family().to_owned())
            .into();
        let font_size = values
            .as_ref()
            .and_then(|values| {
                terminal_number(
                    values,
                    "font-size",
                    sf_workspace::client_state::ResolvedSettings::terminal_font_size,
                )
            })
            .unwrap_or_else(super::default_font_size) as f32;
        let line_height_percent = values
            .as_ref()
            .and_then(|values| {
                terminal_number(
                    values,
                    "line-height-percent",
                    sf_workspace::client_state::ResolvedSettings::terminal_line_height_percent,
                )
            })
            .unwrap_or_else(super::default_line_height_percent);
        let caret_shape = values.as_ref().and_then(terminal_caret).unwrap_or_default();
        let default_profile = values
            .as_ref()
            .and_then(terminal_profile)
            .map(sf_protocol::terminal::TerminalProfileId::new);
        // 操作権の owner と比較するため、この接続自身の caller id を覚える。
        let caller_id = session.backend().caller_id();
        let mut locale = sf_ui_kit::localization::Localizer::bundled();
        if let Some(values) = values.as_ref() {
            locale.set_active(&values.locale());
        }
        let sessions = TerminalSessions::new(session, root.clone(), conversation.clone());
        let live_sessions = Arc::clone(&sessions.live_sessions);
        let mut feature = Self {
            worker: sf_workspace::runtime::client_adapter::ClientWorker::new(sessions),
            live_sessions,
            extension_settings,
            terminals,
            owners: HashMap::new(),
            caller_id,
            locale,
            projected: 0,
            discovered: Vec::new(),
            selected: None,
            selected_by_context: HashMap::new(),
            bound_resource: None,
            focus: cx.focus_handle(),
            marked: String::new(),
            selection: None,
            selecting: false,
            inputs: Vec::new(),
            input_sequence: 0,
            input_flush_scheduled: false,
            input_recovery: false,
            resyncing_inputs: false,
            input_epoch: 0,
            input_error: None,
            context_menu: None,
            context_anchor: None,
            dialog: None,
            dialog_subscription: None,
            dialog_terminal: None,
            font_family,
            font_size,
            line_height_percent,
            caret_shape,
            profiles: sf_protocol::terminal::TerminalProfiles::default(),
            profiles_catalog: settings_catalog,
            default_profile,
            auto_start: AutoStart::Idle,
            pending_auto_start: false,
            tab_visible: false,
            #[cfg(test)]
            projections: 0,
            profiles_loaded: false,
            profiles_retry: false,
            last_metrics: None,
            pending_size: None,
            last_size: None,
            line_cache: Default::default(),
            pending_output_render: false,
            visible_output: None, // None = 未処理
            root,
            conversation,
            requests: TerminalRequests::default(),
            message: String::new(),
            message_from_drain: false,
            scroll: sf_ui_kit::components::ScrollState::new(),
            zoom: 0,
        };
        if let Some(coordinator) = coordinator {
            cx.observe(&coordinator, |feature, coordinator, cx| {
                let values = feature
                    .extension_settings
                    .as_ref()
                    .and_then(|session| session.resolved())
                    .unwrap_or_else(|| coordinator.read(cx).values.clone());
                feature.apply_terminal_appearance(&values, cx);
            })
            .detach();
        }
        feature.load_profiles(cx);
        feature
    }

    /// テスト用: profile の供給元を共有しない実体を作る。
    #[cfg(test)]
    pub(crate) fn test_new(
        session: TerminalSession,
        root: Option<PathBuf>,
        conversation: ConversationId,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        Self::new(
            session,
            root,
            conversation,
            std::rc::Rc::new(std::cell::RefCell::new(
                super::TerminalProfileCatalog::default(),
            )),
            None,
            cx,
        )
    }

    /// Host が許可する profile を worker 経由で取得する。UI thread を止めない。
    fn load_profiles(&mut self, cx: &mut gpui::Context<Self>) {
        self.profiles_loaded = false;
        let Some(root) = self.root.clone() else {
            self.profiles = sf_protocol::terminal::TerminalProfiles::default();
            self.profiles_retry = false;
            super::publish_profile_catalog(&self.profiles, &self.profiles_catalog, cx);
            self.profiles_loaded = true;
            return;
        };
        let load_root = root.clone();
        let _ = self.worker.submit(
            cx,
            move |sessions| Ok(sessions.session.profiles(&load_root)),
            move |feature, result, cx| {
                if feature.root.as_deref() != Some(root.as_path()) {
                    return;
                }
                match result {
                    Ok(Ok(profiles)) => {
                        feature.profiles = profiles;
                        feature.profiles_retry = false;
                        feature.profiles_loaded = true;
                    }
                    Ok(Err(_)) | Err(_) => {
                        feature.profiles = sf_protocol::terminal::TerminalProfiles::default();
                        feature.profiles_retry = true;
                        feature.profiles_loaded = false;
                    }
                }
                super::publish_profile_catalog(&feature.profiles, &feature.profiles_catalog, cx);
                // profile が揃ってから既定 profile を解決する。
                feature.ensure_auto_start(cx);
                cx.notify();
            },
        );
    }

    pub(super) fn active_id(&self) -> Option<sf_protocol::terminal::TerminalId> {
        if let Some(id) = &self.bound_resource {
            return self
                .terminals
                .iter()
                .find(|terminal| &terminal.id == id)
                .map(|terminal| terminal.id.clone());
        }
        self.selected
            .as_ref()
            .filter(|id| self.terminals.iter().any(|terminal| terminal.id == **id))
            .cloned()
            .or_else(|| self.terminals.last().map(|terminal| terminal.id.clone()))
    }

    pub(super) fn active_screen(&self) -> Option<&sf_protocol::terminal::TerminalScreen> {
        let active = self.active_id()?;
        self.terminals
            .iter()
            .find(|terminal| terminal.id == active)
            .map(|terminal| &terminal.screen)
    }

    /// ローカライズされた文言を解決する。
    pub(super) fn t(&self, key: &str) -> String {
        self.locale
            .resolve(&sf_ui_kit::localization::MessageId::new(key))
    }

    /// 画面サイズの優先権を持つ別の Client。自分が優先ウィンドウなら `None`。
    ///
    /// 入力は優先権と無関係に全ウィンドウから行える。優先権が無い間は PTY の
    /// 画面サイズを変えず、受け取った画面を全体フィットで表示する。
    pub(super) fn foreign_priority(&self) -> Option<String> {
        let id = self.active_id()?;
        let owner = self.owners.get(id.as_str()).cloned().flatten()?;
        (self.caller_id.as_deref() != Some(owner.as_str())).then_some(owner)
    }

    /// 平常時は何も出さない。Host 切断やプロセス終了のときだけ案内を出す。
    pub(super) fn notice(&self) -> Option<String> {
        let id = self.active_id()?;
        let terminal = self.terminals.iter().find(|terminal| terminal.id == id)?;
        if !self.message.is_empty() {
            return Some(self.message.clone());
        }
        match terminal.status {
            sf_protocol::terminal::TerminalStatus::Running => None,
            sf_protocol::terminal::TerminalStatus::Disconnected => {
                Some(self.t("terminal.notice.disconnected"))
            }
            sf_protocol::terminal::TerminalStatus::Exited => Some(self.t("terminal.notice.exited")),
            sf_protocol::terminal::TerminalStatus::Failed => Some(self.t("terminal.notice.failed")),
        }
    }
}
