use super::*;

#[test]
fn command_activation_runs_until_the_command_finishes() {
    let mut registry = FeatureRegistry::default();
    let command = CommandId::new("command.search");
    registry
        .register(FeatureDescriptor::bundled(
            "feature.search",
            [ActivationCondition::OnCommand(command.clone())],
        ))
        .unwrap();

    registry.activate(ActivationEvent::CommandInvoked(command.clone()));
    registry.set_active_view(UiSlot::ToolDock, Some(ViewId::new("view.search")));
    assert!(registry.state("feature.search").running);

    registry.deactivate_command(&command);
    assert!(registry.state("feature.search").loaded);
    assert!(!registry.state("feature.search").running);
}

#[test]
fn picker_contributions_respect_visibility_conditions() {
    let view = ViewId::new("view.workspace-only");
    let mut registry = FeatureRegistry::default();
    registry
        .register(
            FeatureDescriptor::bundled(
                "feature.workspace-only",
                [ActivationCondition::OnWorkspaceOpen],
            )
            .contributes(
                UiContribution::view(
                    view.clone(),
                    UiSlot::ToolDock,
                    "view.workspace-only.title",
                    "workspace",
                    1,
                )
                .visible_when_workspace_open(),
            ),
        )
        .unwrap();

    assert!(registry.zone_contributions(ZonePosition::Left).is_empty());
    registry.activate(ActivationEvent::WorkspaceOpened);
    assert_eq!(
        registry
            .zone_contributions(ZonePosition::Left)
            .first()
            .and_then(|contribution| contribution.view.as_ref()),
        Some(&view)
    );
}

#[test]
fn providers_share_a_renderer_by_content_type_and_off_removes_public_views() {
    let content_type = "example.grid.v1";
    let renderer = Rc::new(RefCell::new(CounterLifecycle::default()));
    let mut registry = FeatureRegistry::default();
    registry.register_content_renderer(content_type, renderer.clone());
    let declaration = |owner: &str, id: &str| {
        let view = ContributedView {
            id: id.into(),
            content_type: content_type.into(),
            title: "title".into(),
            default_zone: sf_protocol::extension_ui::ContributedZone::Bottom,
            multiple_instances: true,
            open_command: Some(format!("{owner}.open")),
        };
        (
            view.clone(),
            UiContribution::view(view.id, UiSlot::BottomDock, view.title, "terminal", 10)
                .multiple_instances()
                .references_external_resource(),
        )
    };
    registry
        .sync_providers(vec![
            (
                "example.one".into(),
                vec![declaration("example.one", "example.one.view")],
            ),
            (
                "example.two".into(),
                vec![declaration("example.two", "example.two.view")],
            ),
        ])
        .unwrap();
    let first = ViewId::new("example.one.view");
    let second = ViewId::new("example.two.view");
    assert_eq!(registry.content_type(&first), Some(content_type));
    assert_eq!(registry.content_type(&second), Some(content_type));
    assert!(registry.lifecycle(&first).is_some());
    assert!(registry.lifecycle(&second).is_some());
    assert_eq!(registry.provider_view_ids().count(), 2);

    registry
        .sync_providers(vec![(
            "example.two".into(),
            vec![declaration("example.two", "example.two.view")],
        )])
        .unwrap();
    assert!(registry.declaration(&first).is_none());
    assert!(registry.declaration(&second).is_some());
    assert!(registry.content_type(&first).is_none());
    assert!(registry.content_type(&second).is_some());
}
