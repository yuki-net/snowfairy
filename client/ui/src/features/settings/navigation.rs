use super::*;
use crate::components::{
    Icon, IconName, ScrollAxis, scroll_items_viewport, scroll_viewport, selectable_row,
};
use client_ui_kit::{theme, tokens};
use gpui::{Animation, AnimationExt, AnyElement, Context, div, px};
use protocol_types::settings::{OptionSource, SettingControl, SettingDefinition};

impl SettingsFeature {
    /// 行の枠幅。シェブロン枠とアイコン枠を同じ幅にして、アイコンが無い行でも列を揃える。
    const NAV_SLOT: f32 = 16.0;
    /// 1段ぶんのインデント。枠幅と枠間の余白の合計にそろえる。
    const NAV_INDENT: f32 = 20.0;

    pub(super) fn select_page(&mut self, page: &'static str, cx: &mut Context<Self>) {
        if let Some(index) = self
            .visible_pages()
            .iter()
            .position(|candidate| *candidate == page)
        {
            self.content_scroll.handle().scroll_to_top_of_item(index);
            self.pending_scroll = true;
        }
        self.activate_page(page, cx);
        cx.notify();
    }

    /// ページの選択状態と on_open を一箇所で処理する。同じページなら何もしない。
    pub(super) fn activate_page(&mut self, page: &'static str, cx: &mut Context<Self>) -> bool {
        if self.page == page {
            return false;
        }
        self.page = page;
        self.web_message.clear();
        if protocol_types::settings::catalog()
            .page(page)
            .and_then(|page| page.on_open)
            == Some(protocol_types::settings::PageAction::RefreshWeb)
        {
            self.web_request(WebOperation::Refresh, cx);
        }
        true
    }

    pub(super) fn visible_pages(&self) -> Vec<&'static str> {
        let mut pages = Vec::new();
        let catalog = protocol_types::settings::catalog();
        for category in catalog.categories() {
            for id in category.pages {
                if let Some(page) = catalog
                    .page(id)
                    .filter(|page| self.page_available(page) && self.page_matches_search(page))
                {
                    pages.push(page.id);
                }
            }
            for group in category.groups {
                for id in group.pages {
                    if let Some(page) = catalog
                        .page(id)
                        .filter(|page| self.page_available(page) && self.page_matches_search(page))
                    {
                        pages.push(page.id);
                    }
                }
            }
        }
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
                protocol_types::settings::FeaturePage::WebDevices
            )
        ) {
            return self.matches_search(&[
                self.t("settings.web.title"),
                page.description.map(|key| self.t(key)).unwrap_or_default(),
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
        let page = catalog.page(definition.page);
        let category = page.and_then(|page| {
            page.category.and_then(|id| {
                catalog
                    .categories()
                    .iter()
                    .find(|category| category.id == id)
            })
        });
        let group = page.and_then(|page| {
            page.group.and_then(|id| {
                category.and_then(|category| category.groups.iter().find(|group| group.id == id))
            })
        });
        let mut fields = vec![
            category
                .map(|value| self.t(value.label))
                .unwrap_or_default(),
            group.map(|value| self.t(value.label)).unwrap_or_default(),
            page.map(|value| self.t(value.label)).unwrap_or_default(),
            definition.key.as_str().to_owned(),
            self.t(definition.label),
            definition
                .description
                .map(|key| self.t(key))
                .unwrap_or_default(),
        ];
        if let SettingControl::Choice(OptionSource::Values(options)) = &definition.control {
            fields.extend(options.iter().map(|option| self.option_label(option)));
        }
        self.matches_search(&fields)
    }

    fn page_heading_matches_search(&self, page: &protocol_types::settings::SettingPage) -> bool {
        let catalog = protocol_types::settings::catalog();
        let category = page.category.and_then(|id| {
            catalog
                .categories()
                .iter()
                .find(|category| category.id == id)
        });
        let group = page.group.and_then(|id| {
            category.and_then(|category| category.groups.iter().find(|group| group.id == id))
        });
        self.matches_search(&[
            category
                .map(|value| self.t(value.label))
                .unwrap_or_default(),
            group.map(|value| self.t(value.label)).unwrap_or_default(),
            self.t(page.label),
            page.description.map(|key| self.t(key)).unwrap_or_default(),
        ])
    }

    pub(super) fn render_settings_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let workspace_info = self
            .root
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| self.t("settings.no-workspace"));
        let nav = self.render_nav(cx).into_any_element();
        let mut items = self
            .visible_pages()
            .into_iter()
            .map(|page| self.render_page(page, cx).flex_shrink_0())
            .collect::<Vec<_>>();
        if items.is_empty() {
            items.push(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(self.t("settings.search.empty")),
            );
        } else if self.query.trim().is_empty() {
            items.push(
                self.render_workspace_info(cx, workspace_info)
                    .flex_shrink_0(),
            );
        }
        let on_scroll = cx.listener(|this, _, _, cx| {
            this.sync_page_on_scroll = true;
            cx.notify();
        });
        let content = scroll_items_viewport(
            "settings-content-scroll",
            &self.content_scroll,
            items,
            on_scroll,
            cx,
        );

        div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .pt_8()
            .px_4()
            .gap_4()
            .child(
                div()
                    .id("settings-search")
                    .debug_selector(|| "settings-search".into())
                    .w_full()
                    .max_w(px(920.0))
                    .child(self.search.clone()),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(920.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .gap_6()
                    .child(
                        div()
                            .w(px(220.0))
                            .flex_shrink_0()
                            .h_full()
                            .child(scroll_viewport(
                                "settings-nav-scroll",
                                ScrollAxis::Vertical,
                                &self.nav_scroll,
                                nav,
                                cx,
                            )),
                    )
                    .child(div().flex_1().min_w(px(0.0)).h_full().child(content)),
            )
    }

    /// 行は固定幅の枠（シェブロン・アイコン）に分け、アイコンが無い行でもラベルの開始位置を揃える。
    fn render_nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let catalog = protocol_types::settings::catalog();
        let visible = self.visible_pages();
        let mut rows: Vec<AnyElement> = Vec::new();
        for category in catalog.categories() {
            let direct = category
                .pages
                .iter()
                .copied()
                .filter(|id| visible.contains(id))
                .collect::<Vec<_>>();
            let groups = category
                .groups
                .iter()
                .filter(|group| group.pages.iter().any(|id| visible.contains(id)))
                .collect::<Vec<_>>();
            if direct.is_empty() && groups.is_empty() {
                continue;
            }
            if category.separator_before {
                rows.push(
                    div()
                        .mx_2()
                        .my_1()
                        .h(px(1.0))
                        .flex_shrink_0()
                        .bg(theme::colors(cx).border_default)
                        .into_any_element(),
                );
            }
            let expanded = !self.collapsed.contains(category.id);
            let first = direct.first().copied().or_else(|| {
                groups
                    .first()
                    .and_then(|group| group.pages.iter().find(|id| visible.contains(id)).copied())
            });
            rows.push(
                self.nav_row(
                    category.id,
                    0.0,
                    false,
                    Some(expanded),
                    IconName::for_settings(category.icon),
                    self.t(category.label),
                    cx,
                )
                .when_some(first, |row, page| {
                    row.on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
                })
                .into_any_element(),
            );
            if !expanded {
                continue;
            }
            let mut children: Vec<AnyElement> = Vec::new();
            for id in direct {
                if let Some(page) = catalog.page(id) {
                    children.push(self.render_nav_page(page, 1.0, cx).into_any_element());
                }
            }
            for group in groups {
                let expanded = !self.collapsed.contains(group.id);
                let first = group.pages.iter().find(|id| visible.contains(id)).copied();
                children.push(
                    self.nav_row(
                        group.id,
                        1.0,
                        false,
                        Some(expanded),
                        IconName::for_settings(group.icon),
                        self.t(group.label),
                        cx,
                    )
                    .when_some(first, |row, page| {
                        row.on_click(cx.listener(move |this, _, _, cx| this.select_page(page, cx)))
                    })
                    .into_any_element(),
                );
                if !expanded {
                    continue;
                }
                let mut nested: Vec<AnyElement> = Vec::new();
                for id in group
                    .pages
                    .iter()
                    .copied()
                    .filter(|id| visible.contains(id))
                {
                    if let Some(page) = catalog.page(id) {
                        nested.push(self.render_nav_page(page, 2.0, cx).into_any_element());
                    }
                }
                children.push(self.nav_children(group.id, nested));
            }
            rows.push(self.nav_children(category.id, children));
        }
        div()
            .id("main-settings-nav")
            .debug_selector(|| "main-settings-nav".into())
            .w(px(220.0))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .children(rows)
    }

    /// 折りたたみ中の子は描かない。開いたときは少し遅れて現れる。
    fn nav_children(&self, id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .children(rows)
            .with_animation(
                gpui::ElementId::Name(format!("{id}-children").into()),
                Animation::new(std::time::Duration::from_millis(140)),
                |el, delta| el.opacity(delta).relative().top(px(-3.0 * (1.0 - delta))),
            )
            .into_any_element()
    }

    /// シェブロン枠・アイコン枠・ラベルの3列。シェブロンが無い行は枠ごと省き、深さで位置を揃える。
    fn nav_row(
        &self,
        id: &'static str,
        depth: f32,
        selected: bool,
        chevron: Option<bool>,
        icon: Option<IconName>,
        label: String,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let slot = px(Self::NAV_SLOT);
        let mut row = selectable_row(gpui::ElementId::Name(id.into()), selected, cx)
            .h(px(27.0))
            .flex_shrink_0()
            .pl(px(6.0 + depth * Self::NAV_INDENT))
            .pr(tokens::spacing::XS)
            .flex()
            .items_center()
            .text_size(tokens::typography::FONT_SM)
            .text_color(colors.text_primary);
        // シェブロン枠。開閉できない行も同じ幅を空けてアイコン列を揃える。
        row = row.child(match chevron {
            Some(expanded) => div()
                .id(gpui::ElementId::Name(format!("{id}-toggle").into()))
                .size(slot)
                .mr(tokens::spacing::XS)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(tokens::radius::CONTROL)
                .hover(move |style| style.bg(colors.button_background_hover))
                .child(
                    Icon::new(if expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(px(12.0)),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_nav(id, cx))),
            None => div()
                .id(gpui::ElementId::Name(format!("{id}-chevron").into()))
                .size(slot)
                .mr(tokens::spacing::XS)
                .flex_shrink_0(),
        });
        row.child(
            div()
                .size(slot)
                .mr(tokens::spacing::XS)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .when_some(icon, |slot, icon| {
                    slot.child(Icon::new(icon).size(px(16.0)))
                }),
        )
        .child(div().whitespace_nowrap().child(label))
    }

    /// 子行はアイコンもシェブロンも持たない。深さだけを深くする。
    fn render_nav_page(
        &self,
        page: &'static protocol_types::settings::SettingPage,
        depth: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let selected = page.id == self.page;
        let id = page.id;
        let debug = match page.content {
            protocol_types::settings::SettingPageContent::Feature(
                protocol_types::settings::FeaturePage::WebDevices,
            ) => Some("settings-host-web"),
            protocol_types::settings::SettingPageContent::Feature(
                protocol_types::settings::FeaturePage::Extensions,
            ) => Some("settings-extensions"),
            _ => None,
        };
        self.nav_row(id, depth, selected, None, None, self.t(page.label), cx)
            .when_some(debug, |row, debug| row.debug_selector(move || debug.into()))
            .when(page.on_open.is_some(), |row| row.focusable())
            .on_click(cx.listener(move |this, _, _, cx| this.select_page(id, cx)))
    }

    fn toggle_nav(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id);
        }
        cx.notify();
    }

    /// 右の現在ページが変わったとき、左の該当する親を開く。
    pub(super) fn reveal_page(&mut self, page: &'static str) {
        let Some(page) = protocol_types::settings::catalog().page(page) else {
            return;
        };
        if let Some(category) = page.category {
            self.collapsed.remove(category);
        }
        if let Some(group) = page.group {
            self.collapsed.remove(group);
        }
    }

    fn render_page(&self, page_id: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        let catalog = protocol_types::settings::catalog();
        if let Some(page) = catalog.page(page_id) {
            match page.content {
                protocol_types::settings::SettingPageContent::Feature(
                    protocol_types::settings::FeaturePage::WebConnection,
                ) if self.web_access().is_some() => return self.render_web_connection_page(cx),
                protocol_types::settings::SettingPageContent::Feature(
                    protocol_types::settings::FeaturePage::WebDevices,
                ) => return self.render_web_page(cx),
                protocol_types::settings::SettingPageContent::Feature(
                    protocol_types::settings::FeaturePage::Extensions,
                ) => return self.render_extensions_page(cx),
                _ => {}
            }
        }
        let page = catalog.page(page_id).or_else(|| catalog.first_page());
        let mut container = div().w_full().min_w(px(0.0)).flex().flex_col().gap_4();
        let Some(page) = page else {
            return container.child(self.t("settings.empty"));
        };
        container = container.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::colors(cx).text_primary)
                        .child(self.t(page.label)),
                )
                .children(page.description.map(|description| {
                    div()
                        .text_size(px(12.0))
                        .text_color(theme::colors(cx).text_tertiary)
                        .child(self.t(description))
                })),
        );
        let show_page = self.page_heading_matches_search(page);
        let fields = catalog
            .settings_of(page.id)
            .filter(|definition| show_page || self.field_matches_search(definition))
            .map(|definition| self.render_field(definition, cx))
            .collect::<Vec<_>>();
        if !fields.is_empty() {
            container = container.child(
                div()
                    .w_full()
                    .p_4()
                    .rounded(px(8.0))
                    .bg(theme::colors(cx).background_tertiary)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(fields),
            );
        }
        container = container.children(self.render_text_edit_panel(page.id, cx));
        container
    }
}
