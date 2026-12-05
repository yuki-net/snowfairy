use crate::settings::definition::{
    FeaturePage, PAGE_FEATURE_TERMINAL, PAGE_VIEW_TERMINAL_GRID, PageAction, PageAvailability,
    PageProvider, SettingCategory, SettingGroup, SettingPage, SettingPageContent,
};

pub(super) fn categories() -> Vec<SettingCategory> {
    vec![
        SettingCategory {
            id: "general",
            label: "settings.category.general",
            icon: "general",
            separator_before: false,
            pages: &[
                "appearance.theme",
                "appearance.syntax",
                "language.locale",
                "update.channel",
            ],
            groups: &[],
        },
        SettingCategory {
            id: "editor",
            label: "settings.category.editor",
            icon: "appearance",
            separator_before: true,
            pages: &[],
            groups: &[SettingGroup {
                id: "terminal",
                label: "settings.group.terminal",
                icon: "terminal",
                pages: &["terminal.font", "terminal.startup"],
            }],
        },
        // 接続ページはカタログの葉として並べ、画面側が現在の接続情報を表示する。
        SettingCategory {
            id: "connection",
            label: "settings.category.connection",
            icon: "connection",
            separator_before: true,
            pages: &["connection.web", "host.web"],
            groups: &[],
        },
        SettingCategory {
            id: "extensions",
            label: "settings.category.extensions",
            icon: "extensions",
            separator_before: true,
            pages: &["extensions.settings"],
            groups: &[],
        },
    ]
}

pub(super) fn pages() -> Vec<SettingPage> {
    vec![
        SettingPage {
            id: "appearance.theme",
            category: Some("general"),
            group: None,
            label: "settings.page.appearance.theme",
            description: Some("settings.page.appearance.theme.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "appearance.syntax",
            category: Some("general"),
            group: None,
            label: "settings.page.appearance.syntax",
            description: Some("settings.page.appearance.syntax.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "terminal.font",
            category: Some("editor"),
            group: Some("terminal"),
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
            category: Some("editor"),
            group: Some("terminal"),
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
            category: Some("general"),
            group: None,
            label: "settings.page.language.locale",
            description: None,
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "connection.web",
            category: Some("connection"),
            group: None,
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
            category: Some("general"),
            group: None,
            label: "settings.page.update.channel",
            description: Some("settings.page.update.channel.description"),
            content: SettingPageContent::Settings,
            availability: PageAvailability::Always,
            on_open: None,
        },
        SettingPage {
            id: "host.web",
            category: Some("connection"),
            group: None,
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
            category: Some("extensions"),
            group: None,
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
