use super::*;

#[allow(clippy::too_many_arguments)]
pub(in crate::view::desktop::window_host::native_smoke) async fn verify_close_and_persistence(
    this: &WeakEntity<DesktopRoot>,
    handle: gpui::AnyWindowHandle,
    id: DocumentId,
    shared_path: std::path::PathBuf,
    shared_conversation: sf_protocol::ids::ConversationId,
    expected_documents: Vec<DocumentId>,
    child: HostId,
    closing_child_handle: gpui::AnyWindowHandle,
    cx: &mut gpui::AsyncApp,
) {
    // 永続化境界で失敗させ、実Runtimeのcloseと全Windowへの反映を検証する。
    let recorded = std::sync::Arc::new(std::sync::Mutex::new(None));
    let original_conversation = this
        .update(cx, |root, _| {
            let recorded = recorded.clone();
            root.worker.request(move |client| {
                let recording = sf_editor::state::ConversationSession::new(
                    std::sync::Arc::new(SmokeRecordingConversation {
                        inner: client.conversation.repository(),
                        saved: recorded.clone(),
                    }),
                    client.editor.snapshot(),
                );
                let original = std::mem::replace(&mut client.conversation, recording);
                Ok((original, recorded))
            })
        })
        .unwrap();
    let (_original_conversation, recorded) = wait_client(original_conversation).await.unwrap();
    let barrier = this
        .update(cx, |root, _| root.worker.request(|_| Ok(())))
        .unwrap();
    wait_client(barrier).await.unwrap();
    *recorded.lock().unwrap() = None;
    this.update(cx, |root, cx| {
        root.group.update(cx, |group, cx| {
            group.synchronization_required = true;
            cx.notify();
        });
        root.shell.update(cx, |shell, cx| {
            shell.toggle_zone(ZonePosition::Bottom, cx);
        });
        root.schedule_persist(cx);
    })
    .unwrap();
    crate::view::timer::Timer::after(std::time::Duration::from_millis(700)).await;
    let barrier = this
        .update(cx, |root, _| root.worker.request(|_| Ok(())))
        .unwrap();
    wait_client(barrier).await.unwrap();
    assert!(recorded.lock().unwrap().is_none());
    let reconciled = this
        .update(cx, |root, _| {
            root.worker
                .request(|client| Ok(client.reconcile_snapshot()))
        })
        .unwrap();
    let reconciled = wait_client(reconciled).await.unwrap();
    this.update(cx, |root, cx| {
        root.group
            .update(cx, |group, cx| group.publish_reconciled(reconciled, cx));
        root.schedule_persist(cx);
    })
    .unwrap();
    crate::view::timer::Timer::after(std::time::Duration::from_millis(700)).await;
    let barrier = this
        .update(cx, |root, _| root.worker.request(|_| Ok(())))
        .unwrap();
    wait_client(barrier).await.unwrap();
    let saved_view = recorded
        .lock()
        .unwrap()
        .clone()
        .expect("persistence must be retried after the synchronization latch is cleared");
    this.update(cx, |root, cx| {
        let expected = root.persisted_view(cx).layout;
        let active = saved_view
            .1
            .iter()
            .find(|record| Some(&record.id) == saved_view.2.as_ref())
            .expect("recorded active conversation");
        assert_eq!(active.view, expected);
        eprintln!("SMOKE deferred view persistence retries after reconciliation OK");
    })
    .unwrap();
    let saved_conversation = this
        .update(cx, |root, _| {
            root.worker.request(|client| {
                let failing = sf_editor::state::ConversationSession::new(
                    std::sync::Arc::new(SmokeFailConversation),
                    client.editor.snapshot(),
                );
                let original = std::mem::replace(&mut client.conversation, failing);
                Ok((original, client.snapshot()?))
            })
        })
        .unwrap();
    let (saved_conversation, stale_snapshot) = wait_client(saved_conversation).await.unwrap();
    closing_child_handle
        .update(cx, |_, window, cx| {
            this.update(cx, |root, cx| {
                root.close_hosts(child, None, window, cx);
                assert!(root.group.read(cx).closing);
                root.close_hosts(child, None, window, cx);
                root.close_application(window, cx);
                assert!(root.group.read(cx).closing);
                eprintln!("SMOKE concurrent Close and Quit rejected OK");
            })
        })
        .unwrap()
        .unwrap();
    wait_for(this, cx, None).await;
    this.update(cx, |root, cx| {
        let group = root.group.read(cx);
        assert!(!group.closing);
        assert_eq!(group.members.len(), 2);
        assert!(group.documents(child).is_empty());
        assert!(
            group.members[&child]
                .editor
                .read(cx)
                .document_id()
                .is_none()
        );
        assert!(
            group
                .latest
                .as_ref()
                .unwrap()
                .document_owners
                .values()
                .all(|owner| *owner != child)
        );
        assert!(group.status.contains("smoke view persistence failure"));
        eprintln!("SMOKE committed close survives view persistence failure in all windows OK");
    })
    .unwrap();
    // closeより前の応答が遅れて届いても、ShellとEditorを過去へ戻さない。
    let closed = stale_snapshot
        .tabs
        .iter()
        .find(|tab| stale_snapshot.document_owners.get(&tab.id) == Some(&child))
        .unwrap()
        .id
        .clone();
    this.update(cx, |root, cx| {
        let editors = root
            .group
            .read(cx)
            .members
            .values()
            .map(|member| member.editor.clone())
            .collect::<Vec<_>>();
        for editor in editors {
            editor.update(cx, |_, cx| {
                cx.emit(EditorEvent::Snapshot(Box::new(stale_snapshot.clone())));
                cx.emit(EditorEvent::Idle);
            });
        }
    })
    .unwrap();
    wait_for(this, cx, None).await;
    this.update(cx, |root, cx| {
        let group = root.group.read(cx);
        assert!(
            !group
                .layout
                .tabs
                .contains_key(&PanelTab::Document(closed.clone()))
        );
        for member in group.members.values() {
            assert_ne!(member.editor.read(cx).document_id().as_ref(), Some(&closed));
            assert!(
                member
                    .shell
                    .read(cx)
                    .shell
                    .panels()
                    .iter()
                    .all(|panel| !panel.contains(&PanelTab::Document(closed.clone())))
            );
        }
        eprintln!("SMOKE delayed responses keep all editors and shells synchronized OK");
    })
    .unwrap();
    let restored = this
        .update(cx, |root, _| {
            root.worker.request(move |client| {
                client.conversation = saved_conversation;
                Ok(())
            })
        })
        .unwrap();
    wait_client(restored).await.unwrap();
    #[cfg(debug_assertions)]
    let closing_inspector = std::env::var_os("SNOWFAIRY_INSPECTOR_SMOKE")
        .map(|_| crate::view::devtools::native_smoke::open_for_target(closing_child_handle, cx));
    closing_child_handle
        .update(cx, |_, window, cx| {
            this.update(cx, |root, cx| root.close_hosts(child, None, window, cx))
        })
        .unwrap()
        .unwrap();
    wait_for(this, cx, None).await;
    #[cfg(debug_assertions)]
    if let Some(viewer) = closing_inspector {
        assert!(viewer.update(cx, |_, _, _| ()).is_err());
        eprintln!("INSPECTOR_NATIVE_TARGET_CLOSE_PASS");
    }
    this.update(cx, |root, cx| {
        assert_eq!(root.group.read(cx).members.len(), 1);
        assert_eq!(
            root.group.read(cx).latest.as_ref().unwrap().tabs.len(),
            expected_documents.len()
        );
        assert!(
            root.group
                .read(cx)
                .latest
                .as_ref()
                .unwrap()
                .tabs
                .iter()
                .all(|tab| expected_documents.contains(&tab.id))
        );
        assert!(
            root.group
                .read(cx)
                .latest
                .as_ref()
                .unwrap()
                .tabs
                .iter()
                .all(|tab| root.group.read(cx).documents(ROOT_HOST).contains(&tab.id))
        );
        assert!(root.group.read(cx).documents(0).contains(&id));
        root.detach_tab(0, PanelTab::Document(id.clone()), cx);
        eprintln!("SMOKE empty child close and regeneration OK");
        let child = *root
            .group
            .read(cx)
            .members
            .keys()
            .find(|id| **id != 0)
            .unwrap();
        let editor = root.group.read(cx).members[&child].editor.clone();
        editor.update(cx, |editor, cx| {
            editor.submit(
                false,
                |client| {
                    client
                        .editor
                        .save_document()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                },
                cx,
            );
        });
    })
    .unwrap();
    wait_for(this, cx, None).await;
    #[cfg(target_os = "windows")]
    verify_drag_routes(this, handle, &id, cx).await;
    handle
        .update(cx, |_, window, cx| {
            this.update(cx, |root, cx| {
                root.command(UiCommand::NewWindow, window, cx)
            })
        })
        .unwrap()
        .unwrap();
    verify_child_groups(this, id, shared_path, shared_conversation, cx).await;
}
