//! 組み込み Feature と Composition Root が渡す拡張を同じ目録へ登録する。

use sf_app_shell::extension_ui::FeatureRegistry;
use sf_protocol::extension_ui::FeatureDescriptor;

use crate::view::features::id;

/// 本体の組み込み宣言だけを登録した目録。
pub fn bundled_registry() -> FeatureRegistry {
    registry([])
}

/// 組み込み宣言と、Composition Root が組み立てた拡張の宣言を登録する。
pub fn registry(extensions: impl IntoIterator<Item = FeatureDescriptor>) -> FeatureRegistry {
    let mut registry = FeatureRegistry::default();
    let shell = FeatureDescriptor::core(id::FEATURE_SHELL)
        .contributes(
            sf_protocol::extension_ui::UiContribution::panel_view(
                id::VIEW_NOTIFICATIONS,
                sf_protocol::extension_ui::ZonePosition::Right,
                [sf_protocol::extension_ui::ZonePosition::Right],
                "view.notifications",
                "bell",
                0,
            )
            .hidden_in_picker()
            .feature_owned_scroll(),
        )
        .contributes(
            sf_protocol::extension_ui::UiContribution::settings_view(
                id::VIEW_SETTINGS,
                "view.settings",
                "settings",
            )
            .feature_owned_scroll(),
        )
        .contributes(
            sf_protocol::extension_ui::UiContribution::settings_view(
                id::VIEW_EXTENSIONS,
                "view.extensions",
                "blocks",
            )
            .feature_owned_scroll(),
        )
        .contributes(
            sf_protocol::extension_ui::UiContribution::view(
                id::VIEW_QUOTA,
                sf_protocol::extension_ui::UiSlot::ToolDock,
                "view.quota",
                "chart-bar",
                60,
            )
            .hidden_in_picker()
            .feature_owned_scroll(),
        )
        .contributes(
            sf_protocol::extension_ui::UiContribution::view(
                id::VIEW_KEYMAP,
                sf_protocol::extension_ui::UiSlot::ToolDock,
                "view.keymap",
                "keyboard",
                65,
            )
            .hidden_in_picker()
            .feature_owned_scroll(),
        )
        .contributes(
            sf_protocol::extension_ui::UiContribution::view(
                id::VIEW_TOOLBAR_CUSTOMIZE,
                sf_protocol::extension_ui::UiSlot::ToolDock,
                "view.toolbar-customize",
                "settings",
                66,
            )
            .hidden_in_picker()
            .feature_owned_scroll(),
        );
    let builtin = sf_app_shell::chrome::declaration::builtin_chrome();
    let shell = builtin
        .commands
        .iter()
        .filter(|command| command.palette)
        .fold(shell, |descriptor, command| {
            let mut contribution = sf_protocol::extension_ui::UiContribution::command(
                command.id.as_str(),
                command.label.as_str(),
                command.icon.as_str(),
                command.order,
            );
            if let Some(category) = &command.category {
                contribution = contribution.category(category.as_str());
            }
            descriptor.contributes(contribution)
        });
    let descriptors = vec![
        shell,
        FeatureDescriptor::core(id::FEATURE_COMMAND_SEARCH).contributes(
            sf_protocol::extension_ui::UiContribution::view(
                id::VIEW_COMMAND_SEARCH,
                sf_protocol::extension_ui::UiSlot::SideDock,
                "view.command-search",
                "search",
                5,
            )
            .hidden_in_picker()
            .feature_owned_scroll(),
        ),
        sf_editor::descriptor(),
        crate::view::features::conversation::descriptor(),
        sf_files::files_descriptor(),
        crate::view::features::terminal::descriptor(),
        sf_files::resource_descriptor(),
        crate::view::features::v2_panels::descriptor(),
        sf_editor::rust_descriptor(),
    ];
    #[cfg(debug_assertions)]
    let descriptors = {
        let mut descriptors = descriptors;
        // コマンド宣言はコアの宣言表が持つ。ここでは有効化条件だけを足す。
        descriptors.push(FeatureDescriptor::bundled(
            id::FEATURE_DEVTOOLS,
            [sf_protocol::extension_ui::ActivationCondition::OnCommand(
                id::COMMAND_TOGGLE_DEVTOOL.into(),
            )],
        ));
        descriptors
    };
    for descriptor in descriptors.into_iter().chain(extensions) {
        registry
            .register(descriptor)
            .expect("built-in feature IDs are unique");
    }
    registry
}

#[cfg(test)]
mod tests;
