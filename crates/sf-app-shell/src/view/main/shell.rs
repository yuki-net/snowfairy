use super::*;

impl Shell {
    /// Creates a shell around supplied feature views and intercepts Escape to cancel tab drags.
    pub fn new(
        document_view: AnyView,
        views: HashMap<ViewId, AnyView>,
        mut feature_registry: FeatureRegistry,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Err(error) = crate::model::chrome::validate() {
            tracing::error!("組み込み chrome 宣言が不正です: {error}");
        }
        let shell = cx.entity().downgrade();
        // Escape は通常の key binding / Tool の action より先に取り消す。
        let drag_keys = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                let _ = shell.update(cx, |shell, cx| {
                    if shell.cinema_panel.is_some() {
                        shell.cinema_panel = None;
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.custom_shortcut_picker.is_some() {
                        shell.custom_shortcut_picker = None;
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.chrome_context_menu.is_some() {
                        shell.close_chrome_context_menu(cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.panel_context.is_some() {
                        shell.close_panel_context(cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.status_popup != footer::StatusPopup::None {
                        shell.close_status_popups(cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.encoding_confirm.is_some() {
                        shell.close_encoding_confirm(cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if shell.tab_drag.cancel() {
                        shell.drop_target = None;
                        shell.close_drag_preview(cx);
                        cx.stop_active_drag(window);
                        cx.stop_propagation();
                    }
                });
            }
        });
        let shell = cx.entity().downgrade();
        let execute = std::rc::Rc::new(move |command, window: &mut Window, cx: &mut App| {
            let _ = shell.update(cx, |shell, cx| shell.execute_command(command, window, cx));
        });
        let center = cx.new(|cx| sf_ui_kit::notification::Center::new(execute, cx));
        feature_registry.register_shared_view(id::VIEW_NOTIFICATIONS.into(), center.clone().into());
        let notifications =
            cx.observe_global::<sf_ui_kit::notification::Store>(|_, cx| cx.notify());
        cx.default_global::<sf_ui_kit::quota::QuotaState>();
        let quota = cx.observe_global::<sf_ui_kit::quota::QuotaState>(|_, cx| cx.notify());
        for (view, entity) in views {
            feature_registry.register_shared_view(view, entity);
        }
        Self {
            shell: ShellState::default(),
            header_panels: None,
            host: 0,
            group: None,
            detached: false,
            tab_drag: Default::default(),
            drag_preview: None,
            tab_context: None,
            tab_mutations_blocked: false,
            customize_open: false,
            customize_surface: sf_protocol::extension_ui::ChromeSurface::TopBar,
            custom_shortcut_picker: None,
            tab_bounds: Default::default(),
            _drag_keys: drag_keys,
            _notifications: notifications,
            zone_panel_bounds: Default::default(),
            panel_bounds: Default::default(),
            zone_bounds: Default::default(),
            drop_target: None,
            dock_geometry: RefCell::new(None),
            resize_handles: Default::default(),
            icon_motions: Default::default(),
            session: ShellPresentation::default(),
            document_view,
            focus_handle: cx.focus_handle(),
            feature_registry,
            extension_view_titles: HashMap::new(),
            notification_center: center,
            hovered_notification: None,
            quota_open: None,
            chrome_context_menu: None,
            cinema_panel: None,
            panel_context: None,
            status_popup: footer::StatusPopup::None,
            encoding_others_open: false,
            encoding_confirm: None,
            goto_line_draft: String::new(),
            goto_line_input: None,
            _goto_line_subscription: None,
            goto_line_focus_pending: false,
            _quota: quota,
            branch_open: false,
            branch_local_open: false,
            tool_picker_trigger_bounds: Default::default(),
            branch_remote_open: false,
            branch_query: String::new(),
            branch_search: None,
            _branch_search_subscription: None,
            locale: Localizer::bundled(),
            languages: sf_protocol::language::LanguageRegistry::bundled(),
            scroll_states: ShellScrollStates::default(),
            status: String::new(),
            warning: String::new(),
        }
    }
    pub fn update_presentation(&mut self, presentation: ShellPresentation, cx: &mut Context<Self>) {
        self.session = presentation;
        self.shell.synchronize_documents(&self.session.documents);
        self.synchronize_view_instances(cx);
        if self.session.root.is_some() {
            self.feature_registry
                .activate(ActivationEvent::WorkspaceOpened);
        }
        let language = self
            .session
            .active_path()
            .and_then(|path| self.languages.detect_path(path));
        self.feature_registry
            .activate(ActivationEvent::LanguageChanged(language));
        self.refresh_feature_activation(cx);
        cx.notify();
    }
    pub fn t(&self, key: &str) -> String {
        self.locale
            .resolve(&sf_protocol::localization::MessageId::new(key))
    }

    /// 個体を所有する機能へ、View 単位の操作を行う。
    ///
    /// Shell は Terminal などの型を知らないため、永続化やコンテキスト切替は
    /// この入口から View の所有者へ委ねる。
    pub fn with_lifecycle<R>(
        &self,
        view: &ViewId,
        f: impl FnOnce(&dyn crate::view::extension_ui::ViewLifecycle) -> R,
    ) -> Option<R> {
        let lifecycle = self.feature_registry.lifecycle(view)?;
        Some(f(&*lifecycle.borrow()))
    }

    /// タブの Resource を個体へ再適用する。復元したタブと実体を一致させる。
    pub fn bind_view_resources(&mut self, cx: &mut Context<Self>) {
        self.synchronize_view_instances(cx);
        self.refresh_feature_activation(cx);
    }

    /// 個体を所有する機能が持つ Resource の永続化用サマリー。
    pub fn persisted_view_resources(
        &self,
        view: &ViewId,
        cx: &gpui::App,
    ) -> Vec<sf_protocol::extension_ui::PersistedResource> {
        self.with_lifecycle(view, |lifecycle| lifecycle.persisted_resources(cx))
            .unwrap_or_default()
    }

    /// 個体を所有する機能が持つ Resource の所有者。
    pub fn view_resource_owner(
        &self,
        view: &ViewId,
        cx: &gpui::App,
    ) -> Option<sf_protocol::ids::ConversationId> {
        self.with_lifecycle(view, |lifecycle| lifecycle.resource_owner(cx))
            .flatten()
    }

    pub fn tool_close_requires_confirmation(&self, tab: &PanelTab, cx: &gpui::App) -> bool {
        // 復元や再接続が終わる前は Resource の稼働状態を判定できない。
        if tab.resource().is_some()
            && (self
                .feature_registry
                .instance_view(&tab.instance_id())
                .is_none()
                || tab
                    .view_id()
                    .is_none_or(|view| self.feature_registry.lifecycle(view).is_none()))
        {
            return true;
        }
        tab.view_id()
            .and_then(|view| {
                self.with_lifecycle(view, |lifecycle| {
                    lifecycle.requires_close_confirmation(&tab.instance_id(), cx)
                })
            })
            .unwrap_or(false)
    }

    pub fn running_work_requires_confirmation(&self, cx: &gpui::App) -> bool {
        self.shell
            .layout
            .placements()
            .iter()
            .any(|(tab, _)| self.tool_close_requires_confirmation(tab, cx))
    }
    pub(super) fn refresh_feature_activation(&mut self, cx: &mut Context<Self>) {
        self.synchronize_view_instances(cx);
        self.feature_registry
            .set_visible_views(self.shell.visible_views());
    }
    pub(super) fn synchronize_view_instances(&mut self, cx: &mut Context<Self>) {
        for (tab, _) in self.shell.layout.placements() {
            if let PanelTab::Tool { view, instance, .. } = tab {
                // 個体を所有する機能は宣言から解決する。ここでは生成しない。
                if self
                    .feature_registry
                    .declaration(&view)
                    .is_some_and(|declaration| {
                        declaration.instance_policy
                            == sf_protocol::extension_ui::ToolInstancePolicy::Multiple
                    })
                {
                    continue;
                }
                self.feature_registry
                    .ensure_view_instance(&view, &instance, cx);
            }
        }
        self.synchronize_owned_instances(cx);
    }
    /// 個体を所有する機能から、表示中タブの代表個体を引く。
    ///
    /// Terminal のようにタブごとに個体が異なる View は、代表として表示中の
    /// タブの所属を使う。Resource 固定の参照先は各タブ自身が保持する。
    pub fn first_active_tab_of(&self, view: &str) -> Option<PanelTab> {
        self.shell
            .layout
            .placements()
            .into_iter()
            .find(|(tab, _)| {
                tab.view_id()
                    .is_some_and(|candidate| candidate.as_str() == view)
            })
            .map(|(tab, _)| tab)
    }

    pub fn view_state(&self) -> sf_app_core::state::ConversationViewState {
        crate::view::view_state::capture_view_state(&self.shell)
    }

    pub fn restore_view(
        &mut self,
        view: sf_app_core::state::ConversationViewState,
        cx: &mut Context<Self>,
    ) {
        crate::view::view_state::apply_view_state(
            view,
            &mut self.shell,
            &self.session.documents,
            &self.feature_registry,
        );
        self.synchronize_view_instances(cx);
        self.refresh_feature_activation(cx);
        cx.notify();
    }
}
