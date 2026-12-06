use crate::settings::definition::{
    FeaturePage, PAGE_FEATURE_TERMINAL, PAGE_VIEW_TERMINAL_GRID, PageAction, PageAvailability,
    PageProvider, SettingNode, SettingNodeKind, SettingPage, SettingPageContent,
};

const GENERAL_PAGES: &[SettingNode] = &[
    SettingNode::leaf("appearance.theme"),
    SettingNode::leaf("appearance.syntax"),
    SettingNode::leaf("language.locale"),
    SettingNode::leaf("update.channel"),
];

const EDITOR_PAGES: &[SettingNode] = &[
    SettingNode::leaf("terminal.font"),
    SettingNode::leaf("terminal.startup"),
];

const CONNECTION_PAGES: &[SettingNode] = &[
    SettingNode::leaf("connection.web"),
    SettingNode::leaf("host.web"),
];

const EXTENSION_PAGES: &[SettingNode] = &[SettingNode::leaf("extensions.settings")];

/// 設定ナビのツリー。
///
/// 見出し行の子も同じ型なので何段でも入れ子にできるが、今は2段までしか使わない。
pub(super) fn nav() -> Vec<SettingNode> {
    vec![
        SettingNode {
            separator_before: false,
            kind: SettingNodeKind::Branch {
                id: "general",
                label: "settings.category.general",
                icon: "general",
                children: GENERAL_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "editor",
                label: "settings.category.editor",
                icon: "appearance",
                children: EDITOR_PAGES,
            },
        },
        SettingNode {
            separator_before: false,
            kind: SettingNodeKind::Branch {
                id: "connection",
                label: "settings.category.connection",
                icon: "connection",
                children: CONNECTION_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "extensions",
                label: "settings.category.extensions",
                icon: "extensions",
                children: EXTENSION_PAGES,
            },
        },
    ]
}

pub(super) fn pages() -> Vec<SettingPage> {
    vec![
        SettingPage {
            id: "appearance.theme",
            label: "settings.page.appearance.theme",
            description: Some("settings.page.appearance.theme.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "appearance.syntax",
            label: "settings.page.appearance.syntax",
            description: Some("settings.page.appearance.syntax.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "terminal.font",
            label: "settings.page.terminal.font",
            description: None,
            content: SettingPageContent::Settings,
            availability: PageAvailability::UnlessFeatureViewActive {
                owner: PAGE_FEATURE_TERMINAL,
                content_type: PAGE_VIEW_TERMINAL_GRID,
            },
            on_open: None,
        },
        SettingPage {
            id: "terminal.startup",
            label: "settings.page.terminal.startup",
            description: Some("settings.page.terminal.startup.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::UnlessFeatureViewActive {
                owner: PAGE_FEATURE_TERMINAL,
                content_type: PAGE_VIEW_TERMINAL_GRID,
            },
            on_open: None,
        },
        SettingPage {
            id: "language.locale",
            label: "settings.page.language.locale",
            description: None,
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "connection.web",
            label: "settings.page.connection.web",
            description: Some("settings.page.connection.web.description"),
            content: SettingPageContent::Feature(FeaturePage::WebConnection),
            availability: PageAvailability::Provided {
                provider: PageProvider::WebAccess,
            },
            on_open: None,
        },
        SettingPage {
            id: "update.channel",
            label: "settings.page.update.channel",
            description: Some("settings.page.update.channel.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "host.web",
            label: "settings.web.title",
            description: Some("settings.web.description"),
            content: SettingPageContent::Feature(FeaturePage::WebDevices),
            availability: PageAvailability::Provided {
                provider: PageProvider::WebControl,
            },
            on_open: Some(PageAction::RefreshWeb),
        },
        SettingPage {
            id: "extensions.settings",
            label: "settings.extensions.title",
            description: None,
            content: SettingPageContent::Feature(FeaturePage::Extensions),
            availability: PageAvailability::Provided {
                provider: PageProvider::ExtensionSettings,
            },
            on_open: None,
        },
    ]
}
