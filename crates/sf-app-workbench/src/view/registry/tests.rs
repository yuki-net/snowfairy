use super::*;
use sf_app_shell::extension_ui::ActivationEvent;
use sf_protocol::extension_ui::{PanelScrollPolicy, ScrollAxis, UiSlot, ViewId, ZonePosition};

#[test]
fn built_in_features_follow_documented_activation_boundaries() {
    let mut registry = bundled_registry();
    assert!(registry.state(id::FEATURE_EDITOR).running);
    assert!(!registry.state(id::FEATURE_FILES).loaded);
    assert!(!registry.state(id::FEATURE_RESOURCES).running);

    registry.activate(ActivationEvent::WorkspaceOpened);
    assert!(registry.state(id::FEATURE_FILES).running);
    assert!(!registry.state(id::FEATURE_RESOURCES).running);

    registry.set_active_view(UiSlot::BottomDock, Some(ViewId::new(id::VIEW_RESOURCES)));
    assert!(registry.state(id::FEATURE_RESOURCES).running);
    registry.set_active_view(UiSlot::BottomDock, Some(ViewId::new(id::VIEW_TERMINAL)));
    assert!(!registry.state(id::FEATURE_RESOURCES).running);
}

#[test]
fn prototype_tab_views_and_their_commands_are_not_declared() {
    let registry = bundled_registry();
    for removed in ["snowfairy.view.search", "snowfairy.view.preview"] {
        assert!(
            registry.declaration(&ViewId::new(removed)).is_none(),
            "{removed} は削除済みのタブ内機能"
        );
    }
    let palette = registry
        .contributions(UiSlot::CommandPalette)
        .into_iter()
        .filter_map(|contribution| contribution.command.as_ref())
        .map(|command| command.as_str().to_owned())
        .collect::<Vec<_>>();
    for removed in [
        "snowfairy.command.find-workspace",
        "snowfairy.command.toggle-preview",
    ] {
        assert!(
            !palette.iter().any(|command| command == removed),
            "{removed}"
        );
    }
    // ヘッダー右上のクイック検索は主導線として残す。
    assert!(
        registry
            .declaration(&ViewId::new(id::VIEW_COMMAND_SEARCH))
            .is_some()
    );
}

#[test]
fn terminal_is_the_only_multiple_instance_built_in_view() {
    let registry = bundled_registry();
    let policy = |view_id: &str| {
        [
            ZonePosition::Main,
            ZonePosition::Left,
            ZonePosition::Bottom,
            ZonePosition::Right,
        ]
        .into_iter()
        .flat_map(|position| registry.zone_contributions(position))
        .find(|contribution| {
            contribution
                .view
                .as_ref()
                .is_some_and(|view| view.as_str() == view_id)
        })
        .map(|contribution| contribution.instance_policy)
        .expect("built-in view is registered")
    };
    // Terminal だけをタブ単位の個体にする。他の Tool は単一実体を共有する。
    assert_eq!(
        policy(id::VIEW_TERMINAL),
        sf_protocol::extension_ui::ToolInstancePolicy::Multiple
    );
    for view in [
        id::VIEW_FILES,
        id::VIEW_RESOURCES,
        id::VIEW_PROJECT_TASKS,
        id::VIEW_SETTINGS,
        id::VIEW_EXTENSIONS,
    ] {
        assert_eq!(
            policy(view),
            sf_protocol::extension_ui::ToolInstancePolicy::Shared,
            "{view}"
        );
    }
}

#[test]
fn process_features_declare_workspace_process_capability() {
    for feature in [id::FEATURE_TERMINAL, id::FEATURE_RUST] {
        let descriptor = bundled_registry()
            .descriptor(feature)
            .expect("built-in descriptor exists")
            .clone();
        assert!(
            descriptor
                .required_capabilities
                .iter()
                .any(|capability| capability.as_str() == "workspace.process")
        );
    }
}

#[test]
fn built_in_views_declare_scroll_ownership() {
    let registry = bundled_registry();
    let policy = |view_id: &str| {
        [
            ZonePosition::Main,
            ZonePosition::Left,
            ZonePosition::Bottom,
            ZonePosition::Right,
        ]
        .into_iter()
        .flat_map(|position| registry.zone_contributions(position))
        .find(|contribution| {
            contribution
                .view
                .as_ref()
                .is_some_and(|view| view.as_str() == view_id)
        })
        .map(|contribution| contribution.scroll_policy)
        .expect("built-in view is registered")
    };

    for view in [
        id::VIEW_COMMAND_SEARCH,
        id::VIEW_TERMINAL,
        id::VIEW_SETTINGS,
        id::VIEW_EXTENSIONS,
    ] {
        assert_eq!(policy(view), PanelScrollPolicy::FeatureOwned);
    }

    for view in [id::VIEW_FILES, id::VIEW_PROJECT_TASKS, id::VIEW_RESOURCES] {
        assert_eq!(
            policy(view),
            PanelScrollPolicy::Panel(ScrollAxis::Both),
            "{view}"
        );
    }
}
/// Git のような外部拡張の宣言は本体の目録に含めず、Composition Root が渡す。
#[test]
fn extension_descriptors_join_the_registry_without_being_built_in() {
    let view = ViewId::new("ext.example.view");
    let mut registry = registry([FeatureDescriptor::bundled(
        "ext.example",
        [sf_protocol::extension_ui::ActivationCondition::OnView(
            view.clone(),
        )],
    )
    .contributes(sf_protocol::extension_ui::UiContribution::view(
        view.as_str(),
        UiSlot::ToolDock,
        "view.git",
        "git",
        10,
    ))]);
    assert!(registry.descriptor("ext.example").is_some());
    assert!(!registry.state("ext.example").running);

    registry.set_active_view(UiSlot::ToolDock, Some(view));
    assert!(registry.state("ext.example").running);
}

#[test]
fn settings_view_is_available_only_in_main_panel() {
    let registry = bundled_registry();
    for view_id in [id::VIEW_SETTINGS, id::VIEW_EXTENSIONS] {
        let contribution = registry
            .zone_contributions(sf_protocol::extension_ui::ZonePosition::Main)
            .into_iter()
            .find(|contribution| {
                contribution
                    .view
                    .as_ref()
                    .is_some_and(|view| view.as_str() == view_id)
            })
            .expect("settings view is registered");
        assert_eq!(
            contribution.allowed_zones,
            [sf_protocol::extension_ui::ZonePosition::Main]
        );
        assert!(
            registry
                .zone_contributions(sf_protocol::extension_ui::ZonePosition::Left)
                .into_iter()
                .all(|candidate| candidate
                    .view
                    .as_ref()
                    .is_none_or(|view| view.as_str() != view_id))
        );
    }
}

#[test]
fn workbench_commands_are_registered_through_the_core_registry() {
    let registry = bundled_registry();
    let commands = registry
        .contributions(UiSlot::CommandPalette)
        .into_iter()
        .filter_map(|contribution| contribution.command.as_ref())
        .map(|command| command.as_str().to_owned())
        .collect::<Vec<_>>();

    for command in [
        id::COMMAND_BIND_VIEW_SHARED,
        id::COMMAND_ACCEPT_REMOTE_WORKBENCH,
        id::COMMAND_RETRY_LOCAL_WORKBENCH,
    ] {
        assert!(commands.iter().any(|registered| registered == command));
    }
}

#[cfg(debug_assertions)]
#[test]
fn debug_build_registers_inspector_command() {
    let registry = bundled_registry();
    assert!(
        registry
            .contributions(UiSlot::CommandPalette)
            .iter()
            .any(|contribution| contribution
                .command
                .as_ref()
                .is_some_and(|command| { command.as_str() == id::COMMAND_TOGGLE_DEVTOOL }))
    );
}

#[cfg(not(debug_assertions))]
#[test]
fn release_build_does_not_register_inspector_command() {
    assert!(
        bundled_registry()
            .contributions(UiSlot::CommandPalette)
            .iter()
            .all(|contribution| {
                contribution.command.as_ref().is_none_or(|command| {
                    command.as_str() != "snowfairy.command.dev.toggle-devtool"
                })
            })
    );
}
