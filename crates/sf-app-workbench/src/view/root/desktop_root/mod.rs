use super::*;

impl DesktopRoot {
    /// Creates a root window's features, shared client worker, and window group.
    /// Installs command, snapshot, persistence, and close subscriptions and focuses the editor.
    pub(crate) fn new(
        session: EditorSession,
        services: DesktopServices,
        initial: InitialView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        OpenRoots::register(window.window_handle(), cx.entity().downgrade(), cx);
        let factory = crate::view::app::WindowFactory::new(&session, &services);
        let connection = services.connection.clone();
        let declaration_cache = services.declaration_cache.clone();
        let chrome_layout_restored = declaration_cache.is_none();
        let workbench_watch = services.workbench_watch.clone();
        let session_view = services.session_view.clone();
        let session_view_watch = session_view.as_ref().map(|handle| handle.watch().clone());
        // 共有 view・Workbench・文書の変更通知は platform 共通の port から受け取る。
        let notifications = sf_app_core::state::SyncNotifications::new(
            session_view.as_ref(),
            workbench_watch.clone(),
        );
        let workbench_revision = workbench_watch
            .as_ref()
            .map(sf_app_core::state::WorkbenchWatch::revision)
            .unwrap_or_default();
        let terminal_context = services.conversation.active_id().clone();
        let terminal_root = session.workspace_root().map(ToOwned::to_owned);
        let initial_locale = services.settings.settings().locale();
        let document_connection = Some(session.document_connection());
        let initial_workspace = session.workspace_id().cloned();
        #[cfg_attr(target_family = "wasm", allow(unused_mut))]
        let mut document_client = DocumentClient::new(
            session,
            services.conversation,
            Some(std::sync::Arc::new(services.panels.clone())),
            session_view.clone(),
        );
        #[cfg(not(target_family = "wasm"))]
        let extension_contributions = services
            .extension_loader
            .as_ref()
            .map(|_| services.settings.extension_contributions());
        #[cfg(not(target_family = "wasm"))]
        if let (Some(loader), Some(contributions)) = (
            services.extension_loader.clone(),
            extension_contributions.clone(),
        ) {
            let mut loading =
                crate::view::extension_loading::ExtensionLoading::new(contributions, loader);
            loading.set_workspace(initial_workspace.clone());
            document_client.extension_loading = Some(loading);
        }
        let worker = ClientWorker::new(document_client);
        let process_worker = ClientWorker::new(ProcessWorker::new(
            services.process.clone(),
            initial_workspace.clone(),
        ));
        let editor =
            cx.new(|cx| Editor::new_with_subscription(worker.clone(), document_connection, cx));
        let files = cx.new(FilesFeature::new_in);
        let resources = cx.new(|cx| {
            ResourceManagerFeature::new_in(cx, process_worker, initial_workspace.clone())
        });
        // Workspace は最初の snapshot で反映する。
        let v2_panels = cx.new(|_| V2PanelsFeature::new(services.panels.clone()));
        let panels_header = cx.new(|cx| PanelsHeader::new(v2_panels.clone(), cx));
        let panels_subscriptions = [
            cx.subscribe(&v2_panels, |root, _, event: &V2PanelsEvent, cx| {
                root.on_panels_event(event, cx)
            }),
            // 確認ダイアログは画面全体へ重ねるため、本体が再描画する。
            cx.observe(&v2_panels, |_, _, cx| cx.notify()),
        ];
        let conversation = cx.new(ConversationFeature::new_in);
        // 設定画面より先に供給元の置き場を用意する。Settings はここだけを購読する。
        SettingsSources::init(cx);
        let settings =
            cx.new(|cx| SettingsFeature::with_web_access(cx, services.web_access_control.clone()));
        let extensions = cx.new(SettingsFeature::extensions_view);
        let quota = cx.new(crate::view::features::quota::QuotaFeature::new);
        let keymap = cx.new(crate::view::features::keymap::KeymapFeature::new);
        if let Some(coordinator) =
            sf_app_shell::runtime::settings_coordinator::SettingsCoordinator::try_shared(cx)
        {
            let values = coordinator.read(cx).values.clone();
            crate::view::features::quota::sync_quota_state(&values, cx);
        }
        #[cfg(target_family = "wasm")]
        let extension_contributions = sf_app_core::state::web_host::extension_contributions();
        let locale_contributions = extension_contributions.clone();
        settings.update(cx, |settings, cx| {
            settings.set_extension_contributions(extension_contributions.clone(), cx)
        });
        extensions.update(cx, |extensions, cx| {
            extensions.set_extension_contributions(extension_contributions, cx)
        });
        #[cfg(not(target_family = "wasm"))]
        settings.update(cx, |settings, _| {
            settings.set_extension_manager(services.extension_manager.clone());
            settings
                .set_extension_capability_manager(services.extension_capability_manager.clone());
        });
        #[cfg(not(target_family = "wasm"))]
        extensions.update(cx, |extensions, _| {
            extensions.set_extension_manager(services.extension_manager.clone());
            extensions
                .set_extension_capability_manager(services.extension_capability_manager.clone());
        });
        let update = services
            .updater
            .clone()
            .map(|updater| cx.new(|cx| UpdateFeature::new(updater, cx)));
        let root = cx.entity().downgrade();
        let quick_search = cx.new(|cx| {
            QuickSearch::new(cx, move |event, window, cx| {
                let _ = root.update(cx, |root, cx| {
                    match event {
                        QuickSearchEvent::Execute(command) => root
                            .shell
                            .update(cx, |shell, cx| shell.execute_command(command, window, cx)),
                        QuickSearchEvent::Dismiss => {
                            if let Some(PathRequest::CloseSave(sender)) = root.path_request.take() {
                                let _ = sender.send(Err("保存をキャンセルしました".into()));
                            }
                            root.shell
                                .update(cx, |shell, cx| shell.close_zone(ZonePosition::Right, cx));
                        }
                        QuickSearchEvent::SubmitPath(path) => {
                            root.submit_path(path, cx);
                            root.shell
                                .update(cx, |shell, cx| shell.close_zone(ZonePosition::Right, cx));
                        }
                    }
                    crate::view::gpui_compat::focus(window, &root.editor.focus_handle(cx), cx);
                });
            })
        });
        let universal_root = cx.entity().downgrade();
        let universal_search = cx.new(|cx| {
            QuickSearch::new(cx, move |event, window, cx| {
                let _ = universal_root.update(cx, |root, cx| {
                    root.close_universal_search(window, cx);
                    if let QuickSearchEvent::Execute(command) = event {
                        root.shell
                            .update(cx, |shell, cx| shell.execute_command(command, window, cx));
                    }
                });
            })
        });
        let views = HashMap::<ViewId, AnyView>::from([
            (id::VIEW_FILES.into(), files.clone().into()),
            (id::VIEW_RESOURCES.into(), resources.clone().into()),
            (id::VIEW_V2_PANELS.into(), v2_panels.clone().into()),
            (id::VIEW_PROJECT_TASKS.into(), conversation.clone().into()),
            (id::VIEW_SETTINGS.into(), settings.clone().into()),
            (id::VIEW_EXTENSIONS.into(), extensions.clone().into()),
            (id::VIEW_QUOTA.into(), quota.clone().into()),
            (id::VIEW_KEYMAP.into(), keymap.clone().into()),
            (id::VIEW_COMMAND_SEARCH.into(), quick_search.clone().into()),
        ]);
        let shell = cx.new(|cx| {
            Shell::new(
                editor.clone().into(),
                views,
                crate::view::registry::registry([]),
                cx,
            )
        });
        let terminal_backend = services.terminal.backend();
        // Terminal を設定の供給元として登録する。
        let terminal_settings = crate::view::features::terminal::register_settings_source(cx);
        let terminal_context = std::rc::Rc::new(std::cell::RefCell::new(TerminalContext {
            root: terminal_root.clone(),
            conversation: terminal_context,
        }));
        let terminal = crate::view::features::terminal::terminal_lifecycle(
            crate::view::features::terminal::TerminalTabSource {
                backend: terminal_backend,
                context: terminal_context,
                settings: terminal_settings,
            },
        );
        shell.update(cx, |shell, cx| {
            shell.header_panels = Some(panels_header.into());
            shell.set_locale(initial_locale.clone(), cx);
            if let Some(update) = update.clone() {
                update.update(cx, |update, cx| {
                    update.set_locale(initial_locale.clone(), cx)
                });
            }
            shell.register_content_renderer(
                crate::view::features::terminal::CONTENT_TYPE,
                terminal.clone(),
                cx,
            );
            shell.configure_view_lifecycles(terminal.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
            shell.open_view_in_zone(ZonePosition::Left, id::VIEW_PROJECT_TASKS.into(), cx);
            if initial.show_terminal {
                shell.open_view_in_zone(ZonePosition::Bottom, id::VIEW_TERMINAL.into(), cx);
            }
            // 接続時に取得した Host の Workbench で初期表示を復元する（Web のみ値を返す）。
            if let Some(view) = crate::view::app::SessionViewHandle::restore_view() {
                shell.restore_view(view, cx);
            }
        });
        // Resource Manager と v2 パネルは表示中だけ取得する。初期 Layout を反映する。
        let visible = |view| shell.read(cx).shell.view_visible_in_layout(view);
        let resources_visible = visible(id::VIEW_RESOURCES);
        let panels_visible = visible(id::VIEW_V2_PANELS);
        resources.update(cx, |view, cx| view.set_visible(resources_visible, cx));
        v2_panels.update(cx, |view, cx| view.set_visible(panels_visible, cx));
        let group = cx.new(|_| {
            crate::view::window_host::WindowGroup::new(
                window,
                editor.clone(),
                shell.clone(),
                initial_locale,
            )
        });
        shell.update(cx, |shell, _| shell.group = Some(group.entity_id()));

        let mut subscriptions = subscriptions::root_subscriptions(
            &group,
            &settings,
            &shell,
            &files,
            &conversation,
            &editor,
            window,
            cx,
        );
        subscriptions.extend(panels_subscriptions);
        let theme_source = NEXT_THEME_SOURCE.fetch_add(1, Ordering::Relaxed);
        subscriptions.push(cx.on_release(move |_, cx| {
            let selected = sf_ui_kit::theme::active_id(cx);
            let _ = sf_ui_kit::theme::replace_source(theme_source, Vec::new(), &selected, cx);
        }));

        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |root, cx| root.request_close(window, cx))
                .unwrap_or(true)
        });
        subscriptions.push(cx.on_app_quit(|root, cx| {
            let view = root.persisted_view(cx);
            if let Some(handle) = &root.session_view {
                // 終了時に購読を解除し、Host 側に残った参加者を残さない。
                handle.close();
            }
            let worker = root.worker.clone();
            let receiver = worker.request(move |client| client.persist_view(view));
            async move {
                let _worker = worker;
                loop {
                    match receiver.try_recv() {
                        Ok(result) => {
                            if let Err(error) = result {
                                tracing::error!(target: "snowfairy::root", "終了時の保存に失敗しました: {error}");
                            }
                            break;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            crate::view::timer::Timer::after(std::time::Duration::from_millis(16)).await;
                        }
                    }
                }
            }
        }));
        crate::view::gpui_compat::focus(window, &shell.read(cx).focus_handle(cx), cx);
        background::start_background(
            cx,
            &services.settings,
            locale_contributions,
            theme_source,
            notifications,
            session_view_watch.is_some(),
            declaration_cache.clone(),
        );
        Self {
            group,
            shell,
            terminal,
            editor,
            files,
            resources,
            v2_panels,
            keymap,
            conversation,
            line_ending_cache: None,
            settings,
            update,
            quick_search,
            universal_search,
            locale_packs: Vec::new(),
            universal_search_open: false,
            universal_previous_focus: None,
            path_request: None,
            _subscriptions: subscriptions,
            double_shift: DoubleShiftDetector::default(),
            worker,
            factory,
            persist_task: None,
            persist_signature: None,
            persist_resource_error: std::cell::Cell::new(None),
            workbench_publish_signature: None,
            session_view,
            session_view_applying: false,
            session_view_pending: false,
            session_view_task: None,
            session_view_stale: false,
            session_view_resync_pending: false,
            #[cfg(not(target_family = "wasm"))]
            native_smoke_requested: initial.native_window_smoke,
            workbench_watch,
            workbench_revision,
            workbench: WorkbenchState::default(),
            connection,
            window_title: None,
            declaration_cache,
            chrome_layout_restored,
        }
    }
}

mod root_render;
