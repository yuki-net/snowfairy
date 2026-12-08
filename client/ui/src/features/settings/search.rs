use super::*;
use protocol_types::settings::{OptionSource, SettingControl, SettingDefinition, SettingPage};

impl SettingsFeature {
    pub(super) fn visible_pages(&self) -> Vec<&'static str> {
        let catalog = protocol_types::settings::catalog();
        let mut pages = catalog
            .nav_pages()
            .into_iter()
            .filter(|page| self.page_available(page) && self.page_matches_search(page))
            .map(|page| page.id)
            .collect::<Vec<_>>();
        for page in catalog.appended_pages() {
            if self.page_available(page) && self.page_matches_search(page) {
                pages.push(page.id);
            }
        }
        pages
    }

    fn page_matches_search(&self, page: &protocol_types::settings::SettingPage) -> bool {
        if matches!(
            page.content,
            protocol_types::settings::SettingPageContent::Feature(
                protocol_types::settings::FeaturePage::LayoutBars
            )
        ) {
            return self.matches_search(&[
                self.t("settings.category.layout"),
                self.t("settings.page.layout.bars"),
                self.t("settings.layout.bars.hint"),
                self.t("settings.field.sidebar-left"),
                self.t("settings.field.sidebar-right"),
                self.t("settings.field.bar-footer"),
                self.t("settings.field.panel-controls"),
                self.t("chrome.sidebar.one-column"),
                self.t("chrome.sidebar.two-columns"),
            ]);
        }
        if matches!(
            page.content,
            protocol_types::settings::SettingPageContent::Feature(
                protocol_types::settings::FeaturePage::WebDevices
            )
        ) {
            return self.matches_search(&[
                self.t("settings.web.title"),
                self.t("settings.web.devices"),
                self.t("settings.web.invite"),
            ]);
        }
        if self.page_heading_matches_search(page)
            || protocol_types::settings::catalog()
                .settings_of(page.id)
                .any(|field| self.field_matches_search(field))
        {
            return true;
        }
        match page.content {
            protocol_types::settings::SettingPageContent::Feature(
                protocol_types::settings::FeaturePage::Extensions,
            ) => self.extension_page_matches_search(),
            _ => false,
        }
    }

    fn extension_page_matches_search(&self) -> bool {
        let catalog_matches = self
            .extension
            .as_ref()
            .and_then(|session| session.snapshot())
            .is_some_and(|snapshot| {
                snapshot.extensions().iter().any(|entry| {
                    self.matches_search(&[
                        entry.id.clone(),
                        entry.version.clone(),
                        self.t("settings.extensions.title"),
                    ])
                })
            });
        catalog_matches
            || self
                .extension_rows()
                .iter()
                .any(|row| self.matches_search(&[row.1.clone(), row.2.clone(), row.0.clone()]))
    }

    pub(super) fn matches_search(&self, fields: &[String]) -> bool {
        let text = fields.join(" ").to_lowercase();
        self.query
            .split_whitespace()
            .all(|term| text.contains(&term.to_lowercase()))
    }

    pub(super) fn field_matches_search(&self, definition: &SettingDefinition) -> bool {
        let catalog = protocol_types::settings::catalog();
        let mut fields = catalog
            .nav_path(definition.page)
            .iter()
            .filter_map(|node| node.label().map(|label| self.t(label)))
            .collect::<Vec<_>>();
        fields.push(
            catalog
                .page(definition.page)
                .map(|page| self.t(page.label))
                .unwrap_or_default(),
        );
        fields.push(definition.key.as_str().to_owned());
        fields.push(self.t(definition.label));
        fields.push(
            definition
                .description
                .map(|key| self.t(key))
                .unwrap_or_default(),
        );
        if let SettingControl::Choice(OptionSource::Values(options)) = &definition.control {
            fields.extend(options.iter().map(|option| self.option_label(option)));
        }
        self.matches_search(&fields)
    }

    pub(super) fn page_heading_matches_search(&self, page: &SettingPage) -> bool {
        let mut fields = protocol_types::settings::catalog()
            .nav_path(page.id)
            .iter()
            .filter_map(|node| node.label().map(|label| self.t(label)))
            .collect::<Vec<_>>();
        fields.push(self.t(page.label));
        self.matches_search(&fields)
    }
}
