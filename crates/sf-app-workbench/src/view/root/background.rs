use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn start_background(
    cx: &mut Context<DesktopRoot>,
    settings_session: &sf_app_core::client_state::SettingsSession,
    locale_contributions: Option<sf_app_core::client_state::ExtensionContributionSession>,
    theme_source: u64,
    notifications: Option<sf_app_core::client_state::SyncNotifications>,
    has_session_view_watch: bool,
    declaration_cache: Option<sf_app_core::client_state::DeclarationCache>,
) {
    // 起動直後はバー配置だけを復元する。拡張宣言は extension_poll が同じ
    // generation でキャッシュから適用するため、ここで世代を進めない。
    if let Some(cache) = declaration_cache {
        cx.spawn(async move |root, cx| {
            let loader = cache.clone();
            let restored = cx
                .background_executor()
                .spawn(async move { loader.load() })
                .await;
            let layout = match restored {
                Ok(restored) => restored.map(|restored| restored.chrome_layout),
                Err(error) => {
                    tracing::warn!(target: "snowfairy::chrome", "バー配置キャッシュを読めません: {error}");
                    None
                }
            };
            let _ = root.update(cx, |root, cx| {
                if let Some(layout) = layout {
                    root.shell.update(cx, |shell, cx| {
                        shell.shell.chrome.restore_layout(layout);
                        cx.notify();
                    });
                }
                root.chrome_layout_restored = true;
            });
        })
        .detach();
    }
    if let Some(session) = locale_contributions {
        let receiver = session.subscribe();
        let settings_watch = settings_session.subscribe();
        cx.spawn(async move |root, cx| {
                let mut first = true;
                loop {
                    let mut changed = first;
                    first = false;
                    while receiver.try_recv().is_ok() {
                        changed = true;
                    }
                    while settings_watch.try_recv().is_ok() {
                        changed = true;
                    }
                    let alive = root
                        .update(cx, |root, cx| {
                            if changed {
                                let snapshot = session.snapshot();
                                let all_shells = root.group.read(cx).members.values().map(|member| member.shell.clone()).collect::<Vec<_>>();
                                let chrome = snapshot
                                    .as_ref()
                                    .map(|snapshot| {
                                        snapshot
                                            .active_chrome()
                                            .map(|(owner, chrome)| (owner.to_owned(), chrome.clone()))
                                            .collect::<Vec<_>>()
                                    })
                                    .unwrap_or_default();
                                for shell in &all_shells {
                                    shell.update(cx, |shell, cx| {
                                        shell.sync_extension_chrome(
                                            chrome.iter().map(|(owner, chrome)| (owner.as_str(), chrome)),
                                            cx,
                                        )
                                    });
                                }
                                if let Some(snapshot) = snapshot.as_ref() {
                                    let live = snapshot
                                        .extensions()
                                        .iter()
                                        .filter(|extension| extension.active == Some(true))
                                        .map(|extension| extension.id.clone())
                                        .collect::<Vec<_>>();
                                    let catalog = snapshot
                                        .extensions()
                                        .iter()
                                        .map(|extension| extension.id.clone())
                                        .collect::<Vec<_>>();
                                    for shell in &all_shells {
                                        shell.update(cx, |shell, cx| {
                                            shell.sync_extension_availability(
                                                live.clone(),
                                                catalog.clone(),
                                                cx,
                                            )
                                        });
                                    }
                                }
                                let packs = snapshot
                                    .as_ref()
                                    .map(|snapshot| snapshot.core_locales())
                                    .unwrap_or_default();
                                let definitions = snapshot.as_ref().map(|snapshot| {
                                    snapshot.contributions().iter()
                                        .flat_map(|contribution| contribution.declaration.themes.iter())
                                        .map(|theme| {
                                            let parsed = sf_ui_kit::theme::ThemeDefinition::from_json(&theme.definition.to_string())?;
                                            if parsed.id.as_str() != theme.id { return Err("theme id mismatch".to_owned()); }
                                            Ok(parsed)
                                        })
                                        .collect::<Result<Vec<_>, String>>()
                                }).unwrap_or_else(|| Ok(Vec::new()));
                                match definitions {
                                    Ok(definitions) => {
                                        let selected = crate::view::features::settings_coordinator::SettingsCoordinator::try_shared(cx)
                                            .map(|settings| sf_protocol::extension_ui::ThemeId::new(settings.read(cx).values.theme().to_owned()))
                                            .unwrap_or_else(|| sf_ui_kit::theme::active_id(cx));
                                        if let Err(id) = sf_ui_kit::theme::replace_source(theme_source, definitions, &selected, cx) {
                                            tracing::warn!(target: "snowfairy::theme", "テーマ ID が重複しています: {}", id.as_str());
                                        }
                                    }
                                    Err(error) => tracing::warn!(target: "snowfairy::theme", "テーマ定義が不正です: {error}"),
                                }
                                root.locale_packs = packs.to_vec();
                                let locale = root.group.read(cx).locale.clone();
                                root.shell.update(cx, |shell, cx| {
                                    shell.set_locale_packs(packs, &locale, cx)
                                });
                                root.quick_search.update(cx, |search, cx| {
                                    search.set_locale_packs(packs, &locale, cx)
                                });
                                root.universal_search.update(cx, |search, cx| {
                                    search.set_locale_packs(packs, &locale, cx)
                                });
                                if let Some(update) = &root.update {
                                    update.update(cx, |update, cx| {
                                        update.set_locale_packs(packs, &locale, cx)
                                    });
                                }
                                cx.refresh_windows();
                            }
                        })
                        .is_ok();
                    if !alive {
                        break;
                    }
                    crate::view::timer::Timer::after(std::time::Duration::from_millis(200)).await;
                }
            })
            .detach();
    }
    // 共有 view・Workbench・文書の変更通知を、platform 共通の port から受け取る。
    // 1つの task で、届いた種類ごとの適用を順に処理する。
    if let Some(mut notifications) = notifications {
        cx.spawn(async move |root, cx| {
            while let Some(event) = notifications.next().await {
                let alive = root.update(cx, |root, cx| match event {
                    sf_app_core::client_state::SyncEvent::SessionView => {
                        root.apply_remote_session_view(cx);
                        root.sync_session_view_stale(cx);
                    }
                    sf_app_core::client_state::SyncEvent::Workbench => {
                        root.apply_remote_workbench(cx)
                    }
                    sf_app_core::client_state::SyncEvent::Documents => {
                        // Web の DocumentConnection は同期購読を持たないため、Host からの
                        // 文書変更通知で Editor に再同期を要求する。
                        root.editor.update(cx, |editor, cx| editor.request_sync(cx));
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
    // 起動時に復元した Workspace は、最初の通知を待たずに購読を始める。
    if has_session_view_watch {
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |root, cx| root.apply_remote_session_view(cx));
        });
    }
}
