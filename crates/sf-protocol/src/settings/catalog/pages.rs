use crate::settings::definition::{
    FeaturePage, PageAction, PageAvailability, PageProvider, SettingNode, SettingNodeKind,
    SettingPage, SettingPageContent,
};

const APPEARANCE_PAGES: &[SettingNode] = &[
    SettingNode::leaf("appearance.theme"),
    SettingNode::leaf("appearance.syntax"),
];

const TERMINAL_PAGES: &[SettingNode] = &[
    SettingNode::leaf("terminal.font"),
    SettingNode::leaf("terminal.startup"),
];

const APP_PAGES: &[SettingNode] = &[
    SettingNode::leaf("language.locale"),
    SettingNode::leaf("update.channel"),
    SettingNode::leaf("app.tabs"),
];

const AI_PAGES: &[SettingNode] = &[SettingNode::leaf("ai.quota")];

const CONNECTION_PAGES: &[SettingNode] = &[SettingNode::leaf("host.web")];

/// 設定ナビのツリー。
///
/// 見出し行の子も同じ型なので何段でも入れ子にできるが、今は2段までしか使わない。
pub(super) fn nav() -> Vec<SettingNode> {
    vec![
        SettingNode {
            separator_before: false,
            kind: SettingNodeKind::Branch {
                id: "appearance",
                label: "settings.category.appearance",
                icon: "appearance",
                children: APPEARANCE_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "terminal",
                label: "settings.category.terminal",
                icon: "terminal",
                children: TERMINAL_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "app",
                label: "settings.category.app",
                icon: "app",
                children: APP_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "ai",
                label: "settings.category.ai",
                icon: "ai",
                children: AI_PAGES,
            },
        },
        SettingNode {
            separator_before: true,
            kind: SettingNodeKind::Branch {
                id: "connection",
                label: "settings.category.connection",
                icon: "connection",
                children: CONNECTION_PAGES,
            },
        },
    ]
}

pub(super) fn pages() -> Vec<SettingPage> {
    vec![
        SettingPage {
            id: "appearance.theme",
            label: "settings.page.appearance.theme",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "appearance.syntax",
            label: "settings.page.appearance.syntax",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "terminal.font",
            label: "settings.page.terminal.appearance",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "terminal.startup",
            label: "settings.page.terminal.startup",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "language.locale",
            label: "settings.page.app.locale",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "update.channel",
            label: "settings.page.app.update",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "app.tabs",
            label: "settings.page.tabs",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "ai.quota",
            label: "settings.page.ai.quota",
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "host.web",
            label: "settings.page.connection.host",
            content: SettingPageContent::Feature(FeaturePage::WebDevices),
            availability: PageAvailability::Provided {
                provider: PageProvider::WebControl,
            },
            on_open: Some(PageAction::RefreshWeb),
        },
        SettingPage {
            id: "extensions.settings",
            label: "settings.extensions.title",
            content: SettingPageContent::Feature(FeaturePage::Extensions),
            availability: PageAvailability::Provided {
                provider: PageProvider::ExtensionSettings,
            },
            on_open: None,
        },
    ]
}
