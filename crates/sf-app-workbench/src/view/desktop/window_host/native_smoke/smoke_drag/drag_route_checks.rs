#[cfg(target_os = "windows")]
pub(in crate::view::desktop::window_host::native_smoke) async fn verify_drag_routes(
    root: &WeakEntity<DesktopRoot>,
    handle: gpui::AnyWindowHandle,
    id: &DocumentId,
    cx: &mut gpui::AsyncApp,
) {
    let (first, second, first_handle, first_shell, second_handle, second_shell, root_shell) = root
        .update(cx, |root, cx| {
            let first = root.group.read(cx).layout.tabs[&PanelTab::Document(id.clone())].0;
            let second = root.group.update(cx, |group, _| group.layout.add_window());
            let group = root.group.clone();
            let weak_root = cx.entity().downgrade();
            let worker = root.worker.clone();
            let options = crate::view::desktop::window_options(cx);
            cx.open_window(options, move |window, cx| {
                cx.new(|cx| WindowHost::new(group, second, weak_root, worker, window, cx))
            })
            .unwrap();
            let members = &root.group.read(cx).members;
            (
                first,
                second,
                members[&first].handle,
                members[&first].shell.clone(),
                members[&second].handle,
                members[&second].shell.clone(),
                root.shell.clone(),
            )
        })
        .unwrap();
    // 新しいNative Windowの生成・初回描画を待つ。
    wait_for(root, cx, Some(3)).await;
    simulate_tab_drag(
        root,
        &first_shell,
        first_handle,
        false,
        Some((second_handle, &second_shell)),
        cx,
    )
    .await;
    wait_for(root, cx, None).await;
    root.update(cx, |root, cx| {
        assert_eq!(root.group.read(cx).documents(second), vec![id.clone()]);
        assert!(root.group.read(cx).documents(first).is_empty());
    })
    .unwrap();
    simulate_tab_drag(
        root,
        &second_shell,
        second_handle,
        false,
        Some((handle, &root_shell)),
        cx,
    )
    .await;
    wait_for(root, cx, None).await;
    root.update(cx, |root, cx| {
        assert!(root.group.read(cx).documents(ROOT_HOST).contains(id));
        assert_eq!(root.editor.read(cx).document_id().as_ref(), Some(id));
    })
    .unwrap();
    simulate_tab_drag(
        root,
        &root_shell,
        handle,
        false,
        Some((second_handle, &second_shell)),
        cx,
    )
    .await;
    wait_for(root, cx, None).await;
    root.update(cx, |root, cx| {
        assert_eq!(root.group.read(cx).documents(second), vec![id.clone()]);
        eprintln!("SMOKE sibling and overlapping Root/child drag redock OK");
    })
    .unwrap();
    first_handle
        .update(cx, |_, window, cx| {
            root.update(cx, |root, cx| root.close_hosts(first, None, window, cx))
                .unwrap();
        })
        .unwrap();
    wait_for(root, cx, Some(2)).await;
}
