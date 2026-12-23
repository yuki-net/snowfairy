use super::*;

use sf_app_shell::runtime::client_adapter::ClientWorkerSubmit;
impl DesktopRoot {
    pub(super) fn dispatch(
        &mut self,
        command: UiCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            UiCommand::Save if self.editor.read(cx).document_id().is_none() => {}
            command @ (UiCommand::MoveTab(_, _)
            | UiCommand::CloseTabs(_)
            | UiCommand::ReleaseTab(_, _)) => self.host_command(0, command, window, cx),
            UiCommand::QuickSearch => {
                self.double_shift.reset();
                let locale = self.group.read(cx).locale.clone();
                let keymap = crate::view::keymap::KeymapRegistry::active(cx).clone();
                let provider = self
                    .shell
                    .read(cx)
                    .command_search_provider(|command| keymap.shortcut_label(command));
                if !self.universal_search_open {
                    self.universal_previous_focus = window.focused(cx);
                }
                self.universal_search_open = true;
                self.universal_search.update(cx, |search, cx| {
                    search.open_universal(provider, &locale, cx)
                });
                crate::view::gpui_compat::focus(
                    window,
                    &self.universal_search.read(cx).focus_handle(),
                    cx,
                );
                cx.notify();
            }
            UiCommand::ActivateDocument(id) => {
                self.editor.update(cx, |editor, cx| editor.activate(id, cx));
                crate::view::gpui_compat::focus(window, &self.editor.focus_handle(cx), cx);
            }
            UiCommand::ActivateViewResource { view, resource } => {
                self.activate_view_resource(view, resource, cx);
                self.schedule_persist(cx);
            }
            UiCommand::CloseDocument(id) => self.close_hosts(0, Some(id), window, cx),
            UiCommand::SelectConversation(id) => self.select_conversation(id, cx),
            UiCommand::SetViewBinding { view, scope } => self.set_view_binding(view, scope, cx),
            UiCommand::AcceptRemoteWorkbench => {
                let admitted = self.worker.submit(
                    cx,
                    |client| {
                        client
                            .conversation
                            .accept_workbench_remote()
                            .map_err(|error| error.to_string())
                    },
                    |root, result, cx| match result {
                        Ok(Some(view)) => {
                            root.workbench.restore_persisted(&view.workbench);
                            root.shell
                                .update(cx, |shell, cx| shell.restore_view(view, cx));
                            root.set_status("HostのWorkbench状態を採用しました".into(), cx);
                        }
                        Ok(None) => {
                            root.set_status("解決するWorkbenchの競合はありません".into(), cx)
                        }
                        Err(error) => root.set_status(error, cx),
                    },
                );
                if let Err(error) = admitted {
                    self.set_status(error, cx);
                }
            }
            UiCommand::RetryLocalWorkbench => {
                let admitted = self.worker.submit(
                    cx,
                    |client| {
                        client
                            .conversation
                            .retry_workbench_local()
                            .map_err(|error| error.to_string())
                    },
                    |root, result, cx| match result {
                        Ok(()) => root.set_status("Workbenchの変更を再送しました".into(), cx),
                        Err(error) => root.set_status(error, cx),
                    },
                );
                if let Err(error) = admitted {
                    self.set_status(error, cx);
                }
            }
            UiCommand::Undo => self.editor.update(cx, |editor, cx| {
                editor.undo(&crate::view::app::Undo, window, cx)
            }),
            UiCommand::Redo => self.editor.update(cx, |editor, cx| {
                editor.redo(&crate::view::app::Redo, window, cx)
            }),
            UiCommand::Find => self.editor.update(cx, |editor, cx| {
                editor.find(&crate::view::app::Find, window, cx)
            }),
            UiCommand::FindNext => self.editor.update(cx, |editor, cx| {
                editor.find_next(&crate::view::app::FindNext, window, cx)
            }),
            UiCommand::Quit => self.close_application(window, cx),
            UiCommand::Copy => self.editor.update(cx, |editor, cx| {
                editor.copy(&crate::view::app::Copy, window, cx)
            }),
            UiCommand::Cut => self.editor.update(cx, |editor, cx| {
                editor.cut(&crate::view::app::Cut, window, cx)
            }),
            UiCommand::Paste => self.editor.update(cx, |editor, cx| {
                editor.paste(&crate::view::app::Paste, window, cx)
            }),
            UiCommand::CloneRepository => self.set_status("Clone from Git は準備中です".into(), cx),

            UiCommand::SwitchWorkspace(workspace) => {
                #[cfg(target_family = "wasm")]
                {
                    self.set_status("Workspaceを切り替えています…".into(), cx);
                    cx.spawn_in(window, async move |this, cx| {
                        match sf_app_core::state::web_host::switch_workspace(&workspace).await {
                            Ok(()) => {
                                // ブラウザーのWindowは閉じると再生成できないため、
                                // 同じWindowのRootを新しいWorkspaceのSessionで組み直す。
                                let outcome = this.update_in(cx, |root, window, cx| {
                                    let (session, services) = crate::view::web_bridge::host_sessions()?;
                                    *root = DesktopRoot::new(
                                        session,
                                        services,
                                        InitialView::default(),
                                        window,
                                        cx,
                                    );
                                    Ok::<_, String>(())
                                });
                                let error = match outcome {
                                    Ok(Ok(())) => None,
                                    Ok(Err(error)) => Some(error),
                                    Err(error) => Some(error.to_string()),
                                };
                                match error {
                                    // 画面の再構築が成功してから URL と保存済み選択を追従させる。
                                    None => {
                                        sf_app_core::state::web_host::finish_workspace_switch();
                                        crate::view::web_bridge::notify_workspace_switched();
                                    }
                                    Some(error) => {
                                        // 画面を作れない場合は、attachmentと複製を元へ戻す。
                                        match sf_app_core::state::web_host::rollback_workspace_switch()
                                            .await
                                        {
                                            Ok(()) => {
                                                let _ = this.update_in(cx, |root, _, cx| {
                                                    root.set_status(
                                                        format!(
                                                            "Workspaceを開けません: {error}（元のWorkspaceへ戻しました）"
                                                        ),
                                                        cx,
                                                    );
                                                });
                                            }
                                            Err(recovery) => {
                                                web_sys::console::error_1(
                                                    &format!(
                                                        "Workspace切替後のUIを組み立てられず、元のWorkspaceへも戻せません: {error} / {recovery}"
                                                    )
                                                    .into(),
                                                );
                                                if let Some(window) = web_sys::window() {
                                                    let _ = window.location().reload();
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                let _ = this.update_in(cx, |root, _, cx| {
                                    root.set_status(
                                        format!("Workspaceを切り替えられません: {error}"),
                                        cx,
                                    );
                                });
                            }
                        }
                    })
                    .detach();
                }
                #[cfg(not(target_family = "wasm"))]
                let _ = workspace;
            }
            UiCommand::ConnectHost => {
                // クリップボードに招待リンクがあれば、選択を求めずそのまま接続する。
                let invitation = crate::view::app::invite_link_in(
                    cx.read_from_clipboard().and_then(|item| item.text()),
                );
                let factory = self.factory.clone();
                let admitted = self.worker.submit(
                    cx,
                    move |_| factory.open_host(invitation),
                    |root, result, cx| {
                        if let Err(error) = result {
                            let title = root.shell.read(cx).t("notification.error.host-launch");
                            sf_ui_kit::notification::publish_error(
                                cx,
                                "host.connection_launcher_failed",
                                &title,
                                error,
                            );
                        }
                    },
                );
                if let Err(error) = admitted {
                    let title = self.shell.read(cx).t("notification.error.host-launch");
                    sf_ui_kit::notification::publish_error(
                        cx,
                        "host.connection_launcher_failed",
                        &title,
                        error,
                    );
                }
            }
            UiCommand::NewWindow => {
                let factory = self.factory.clone();
                let admitted = self.worker.submit(
                    cx,
                    move |_| Ok(factory.build()),
                    |root, result, cx| match result {
                        Ok((editor, services)) => crate::view::app::open_desktop_window(
                            editor,
                            services,
                            InitialView {
                                empty_window: true,
                                ..Default::default()
                            },
                            cx,
                        ),
                        Err(error) => {
                            let title = root.shell.read(cx).t("notification.error.window");
                            sf_ui_kit::notification::publish_error(
                                cx,
                                "window.creation_failed",
                                &title,
                                error,
                            );
                        }
                    },
                );
                if let Err(error) = admitted {
                    let title = self.shell.read(cx).t("notification.error.window");
                    sf_ui_kit::notification::publish_error(
                        cx,
                        "window.creation_failed",
                        &title,
                        error,
                    );
                }
            }
            UiCommand::CloseWindow => {
                self.request_close(window, cx);
            }
            command => {
                self.editor.update(cx, |editor, cx| {
                    editor.submit(
                        false,
                        move |client| match command {
                            UiCommand::NewDocument => {
                                client.editor.new_document();
                                Ok(())
                            }
                            UiCommand::OpenFile => client
                                .editor
                                .choose_file()
                                .map(|_| ())
                                .map_err(|error| error.to_string()),
                            UiCommand::OpenWorkspace => client
                                .editor
                                .choose_workspace()
                                .map(|_| ())
                                .map_err(|error| error.to_string()),
                            UiCommand::OpenRecent(root) => client
                                .editor
                                .open_workspace(root)
                                .map_err(|error| error.to_string()),
                            UiCommand::OpenPath(path) => client
                                .editor
                                .open_path(path)
                                .map_err(|error| error.to_string()),
                            UiCommand::ToggleDirectory(path) => client
                                .editor
                                .toggle_directory(&path)
                                .map_err(|error| error.to_string()),
                            UiCommand::Save => client
                                .editor
                                .save_document()
                                .map(|_| ())
                                .map_err(|error| error.to_string()),
                            UiCommand::SaveAs => client
                                .editor
                                .save_document_as()
                                .map(|_| ())
                                .map_err(|error| error.to_string()),
                            UiCommand::CloseWorkspace => client
                                .editor
                                .close_workspace()
                                .map_err(|error| error.to_string()),
                            UiCommand::NewFolder => client
                                .editor
                                .new_folder()
                                .map_err(|error| error.to_string()),
                            _ => Ok(()),
                        },
                        cx,
                    )
                });
            }
        }
    }
}
