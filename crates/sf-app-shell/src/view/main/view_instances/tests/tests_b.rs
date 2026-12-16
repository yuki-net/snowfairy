use super::*;

#[gpui::test]
fn persistence_can_read_owner_while_feature_is_read(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
        shell
    });
    cx.update(|cx| {
        let _feature_read = lifecycle.borrow();
        assert_eq!(
            shell
                .read(cx)
                .view_resource_owner(&ViewId::new(id::VIEW_TERMINAL), cx),
            None
        );
    });
}

#[gpui::test]
fn extension_view_title_tracks_the_selected_language(cx: &mut gpui::TestAppContext) {
    struct Memory;
    impl sf_protocol::settings::SettingsRepository for Memory {
        fn load(
            &self,
        ) -> Result<sf_protocol::settings::SettingsDocument, sf_protocol::settings::SettingsError>
        {
            Ok(sf_protocol::settings::SettingsDocument::empty(
                sf_protocol::settings::SettingsScope::User,
            ))
        }
        fn save(
            &self,
            _: &sf_protocol::settings::SettingsDocument,
        ) -> Result<(), sf_protocol::settings::SettingsError> {
            Ok(())
        }
    }
    let settings =
        sf_app_core::client_state::SettingsSession::load(std::sync::Arc::new(Memory)).unwrap();
    let contributions = settings.extension_contributions();
    let generation = contributions.begin_reload();
    contributions.apply(generation, serde_json::from_value(serde_json::json!({
            "extensions":[{"id":"example.terminal","version":"1.0.0","installed":true,"enabled":true,"active":true}],
            "contributions":[{"extension_id":"example.terminal",
                "declaration":{"schema":1,"translations":[
                    {"target":"example.terminal","locale":"en-US","messages":{"terminal.title":"Console"}},
                    {"target":"example.terminal","locale":"ja-JP","messages":{"terminal.title":"端末"}}
                ]},
                "views":{"schema":1,"views":[{"id":"example.terminal.view","content_type":"example.grid.v1","title":"terminal.title","default_zone":"bottom"}]}}]
        })).unwrap()).unwrap();
    let snapshot = contributions.snapshot().unwrap();
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let shell = cx.new(|cx| {
        let document = cx.new(|_| Empty);
        Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        )
    });
    shell.update(cx, |shell, cx| {
        let view = ViewId::new(id::VIEW_TERMINAL);
        let tab = PanelTab::tool(view.clone());
        shell.set_extension_view_title(
            view,
            snapshot,
            "example.terminal".into(),
            "terminal.title".into(),
            cx,
        );
        shell.set_locale("en-US".into(), cx);
        assert_eq!(shell.tab_title(ZonePosition::Bottom, &tab), "Console");
        shell.set_locale("ja-JP".into(), cx);
        assert_eq!(shell.tab_title(ZonePosition::Bottom, &tab), "端末");
    });
}

#[gpui::test]
fn a_declared_tab_gets_its_instance_from_the_owning_feature(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
        shell
    });
    shell.update(cx, |shell, cx| {
        shell.open_view_in_zone(ZonePosition::Bottom, ViewId::new(id::VIEW_TERMINAL), cx);
        let tab = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .find(|(tab, _)| {
                tab.view_id()
                    .is_some_and(|view| view.as_str() == id::VIEW_TERMINAL)
            })
            .map(|(tab, _)| tab)
            .expect("タブが増える");
        assert!(
            tab.resource().is_none(),
            "未起動のタブは Resource を持たない"
        );
        assert_eq!(lifecycle.borrow().created, vec![tab.instance_id()]);
        assert!(
            shell
                .feature_registry
                .instance_view(&tab.instance_id())
                .is_some(),
            "個体所有者が作った実体を Shell が表示する"
        );
    });
}

#[gpui::test]
fn external_declaration_uses_the_shared_content_renderer_without_provider_binding(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.register_content_renderer("example.grid.v1", lifecycle.clone(), cx);
        shell
    });
    shell.update(cx, |shell, cx| {
        let contributed = sf_protocol::extension_ui::ContributedView {
            id: "example.extension.view".into(),
            content_type: "example.grid.v1".into(),
            title: "view.title".into(),
            default_zone: sf_protocol::extension_ui::ContributedZone::Bottom,
            multiple_instances: true,
            open_command: Some("example.extension.open".into()),
        };
        let contribution = sf_protocol::extension_ui::UiContribution::view(
            contributed.id.clone(),
            UiSlot::BottomDock,
            contributed.title.clone(),
            "grid",
            10,
        )
        .multiple_instances()
        .references_external_resource();
        shell
            .sync_extension_declarations(
                [(
                    "example.extension".to_owned(),
                    vec![(contributed, contribution)],
                )],
                cx,
            )
            .unwrap();
        let view = ViewId::new("example.extension.view");
        shell.open_view_in_zone(ZonePosition::Bottom, view.clone(), cx);
        let tab = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .find(|(tab, _)| tab.view_id() == Some(&view))
            .map(|(tab, _)| tab)
            .unwrap();
        assert_eq!(lifecycle.borrow().created, vec![tab.instance_id()]);
        shell.rebind_tab_resource(&tab.instance_id(), Some("resource".into()));
        shell
            .sync_extension_declarations(Vec::<(String, Vec<_>)>::new(), cx)
            .unwrap();
        assert!(shell.feature_registry.declaration(&view).is_none());
        assert!(
            shell
                .feature_registry
                .instance_view(&tab.instance_id())
                .is_some()
        );
    });
}
