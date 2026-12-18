use super::*;

pub(super) async fn verify_child_groups(
    this: &WeakEntity<DesktopRoot>,
    id: DocumentId,
    shared_path: std::path::PathBuf,
    shared_conversation: sf_protocol::ids::ConversationId,
    cx: &mut gpui::AsyncApp,
) {
    // NewWindowはworker完了後に開くため、独立Root生成を待ってから検査する。
    wait_for(this, cx, Some(3)).await;
    let (handle, peer) = this
        .update(cx, |root, cx| {
            let own_id = cx.entity_id();
            let own_group = root.group.entity_id();
            let mut peer = None;
            for handle in cx.windows() {
                let found = handle
                    .update(cx, |view, window, cx| {
                        let Ok(entity) = view.downcast::<DesktopRoot>() else {
                            return None;
                        };
                        if entity.entity_id() == own_id {
                            return None;
                        }
                        entity.update(cx, |other, cx| {
                            assert_ne!(other.group.entity_id(), own_group);
                            let before = other.group.read(cx).layout.tabs.len();
                            other.host_command(
                                0,
                                UiCommand::MoveTab(
                                    crate::view::shell::DraggedPanelTab {
                                        group: Some(own_group),
                                        source_host: 0,
                                        source_panel: crate::view::shell::PanelId::new(1),
                                        tab: PanelTab::Document(id.clone()),
                                    },
                                    crate::view::shell::PanelId::new(1),
                                ),
                                window,
                                cx,
                            );
                            assert_eq!(other.group.read(cx).layout.tabs.len(), before);
                        });
                        Some(entity)
                    })
                    .unwrap();
                if found.is_some() {
                    peer = found;
                }
            }
            (
                root.group.read(cx).members[&0].handle,
                peer.expect("independent root B"),
            )
        })
        .unwrap();
    #[cfg(target_os = "windows")]
    {
        let (source, source_shell, owner) = this
            .update(cx, |root, cx| {
                let owner = root.group.read(cx).layout.tabs[&PanelTab::Document(id.clone())].0;
                let member = &root.group.read(cx).members[&owner];
                (member.handle, member.shell.clone(), owner)
            })
            .unwrap();
        let (target, target_shell) = peer
            .update(cx, |root, cx| {
                (
                    root.group.read(cx).members[&ROOT_HOST].handle,
                    root.shell.clone(),
                )
            })
            .unwrap();
        simulate_tab_drag(
            this,
            &source_shell,
            source,
            false,
            Some((target, &target_shell)),
            cx,
        )
        .await;
        wait_for(this, cx, None).await;
        this.update(cx, |root, cx| {
            assert_eq!(
                root.group.read(cx).layout.tabs[&PanelTab::Document(id.clone())].0,
                owner
            );
            assert_eq!(root.group.read(cx).members.len(), 2);
            eprintln!("SMOKE native foreign Window drop keeps source tab OK");
        })
        .unwrap();
    }
    #[cfg(debug_assertions)]
    let peer_inspector = if std::env::var_os("SNOWFAIRY_INSPECTOR_SMOKE").is_some() {
        let targets = this
            .update(cx, |root, cx| {
                root.group
                    .read(cx)
                    .members
                    .values()
                    .map(|member| member.handle)
                    .collect::<Vec<_>>()
            })
            .unwrap();
        for target in targets {
            crate::view::devtools::native_smoke::open_for_target(target, cx);
        }
        let target = peer
            .update(cx, |root, cx| {
                root.group.read(cx).members[&ROOT_HOST].handle
            })
            .unwrap();
        Some(crate::view::devtools::native_smoke::open_for_target(
            target, cx,
        ))
    } else {
        None
    };
    #[cfg(not(debug_assertions))]
    let peer_inspector: Option<gpui::AnyWindowHandle> = None;
    let remaining_windows = 1 + usize::from(peer_inspector.is_some());
    handle
        .update(cx, |_, window, cx| {
            this.update(cx, |root, cx| root.close_hosts(0, None, window, cx))
        })
        .unwrap()
        .unwrap();
    wait_for(&peer.downgrade(), cx, Some(remaining_windows)).await;
    let handle = peer
        .update(cx, |other, cx| {
            assert_eq!(other.group.read(cx).members.len(), 1);
            assert_eq!(cx.windows().len(), remaining_windows);
            other.group.read(cx).members[&0].handle
        })
        .unwrap();
    eprintln!("SMOKE independent group, foreign transfer rejection and root cascade OK");
    if let Some(viewer) = peer_inspector {
        viewer
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        wait_for(&peer.downgrade(), cx, Some(1)).await;
        eprintln!("INSPECTOR_NATIVE_ROOT_CASCADE_PASS");
    }
    let peer_path = shared_path.clone();
    let peer_conversation = shared_conversation.clone();
    peer.update(cx, |other, cx| {
        other.editor.update(cx, |editor, cx| {
            editor.submit(
                false,
                move |client| {
                    client
                        .conversation
                        .switch(&peer_conversation, &mut client.editor)
                        .map_err(|e| e.to_string())?;
                    client
                        .editor
                        .open_path(peer_path)
                        .map_err(|e| e.to_string())
                },
                cx,
            );
        });
    })
    .unwrap();
    wait_for(&peer.downgrade(), cx, None).await;
    handle
        .update(cx, |_, window, cx| {
            peer.update(cx, |other, cx| {
                let id = other.editor.read(cx).document_id().unwrap();
                other.detach_tab(0, PanelTab::Document(id), cx);
                other.command(UiCommand::NewWindow, window, cx);
            })
        })
        .unwrap();
    wait_for(&peer.downgrade(), cx, Some(3)).await;
    let shared_peer = peer
        .update(cx, |_, cx| {
            let own = cx.entity_id();
            cx.windows()
                .into_iter()
                .find_map(|window| {
                    window
                        .update(cx, |view, _, cx| {
                            let entity = view.downcast::<DesktopRoot>().ok()?;
                            if entity.entity_id() == own {
                                return None;
                            }
                            let path = shared_path.clone();
                            let conversation = shared_conversation.clone();
                            entity.update(cx, |other, cx| {
                                other.editor.update(cx, |editor, cx| {
                                    editor.submit(
                                        false,
                                        move |client| {
                                            client
                                                .conversation
                                                .switch(&conversation, &mut client.editor)
                                                .map_err(|e| e.to_string())?;
                                            client.editor.open_path(path).map_err(|e| e.to_string())
                                        },
                                        cx,
                                    );
                                })
                            });
                            Some(entity)
                        })
                        .unwrap()
                })
                .unwrap()
        })
        .unwrap();
    wait_for(&shared_peer.downgrade(), cx, Some(3)).await;
    shared_peer
        .update(cx, |other, cx| {
            assert_eq!(other.editor.read(cx).document_id(), Some(id.clone()))
        })
        .unwrap();
    #[cfg(all(target_os = "windows", debug_assertions))]
    if std::env::var_os("SNOWFAIRY_INSPECTOR_SMOKE").is_some() {
        crate::view::devtools::native_smoke::check_toolbar_hit_test_for_target(handle, cx).await;
    }
    handle
        .update(cx, |_, window, cx| {
            peer.update(cx, |other, cx| other.close_application(window, cx))
        })
        .unwrap();
    eprintln!("SMOKE Quit of multiple groups requested; process must exit");
    eprintln!("WINDOW_HOST_SMOKE_PASS");
}
