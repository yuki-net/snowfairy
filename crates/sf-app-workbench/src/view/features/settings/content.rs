use super::*;
use crate::view::components::{
    ScrollAxis, TextStyle, form, scroll_items_viewport, scroll_viewport, text,
};
use gpui::{Context, div, px};
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    pub(super) fn render_settings_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let nav = self.render_nav(cx).into_any_element();
        let catalog = sf_protocol::settings::catalog();
        let pages = self.visible_pages();
        let sections = pages
            .iter()
            .map(|page| catalog.nav_path(page).first().copied())
            .collect::<Vec<_>>();
        let section_of = |index: usize| -> Option<&'static str> {
            sections
                .get(index)
                .copied()
                .flatten()
                .and_then(|node| node.branch_id())
        };
        let mut items = Vec::new();
        // 1ページを1項目にしてスクロール位置と番号を対応させたまま、
        // カテゴリのカードを項目をまたいで連続させる。
        for (index, page) in pages.iter().copied().enumerate() {
            let first = index == 0 || section_of(index - 1) != section_of(index);
            let last = index + 1 == pages.len() || section_of(index + 1) != section_of(index);
            let mut item = div().flex().flex_col().flex_shrink_0();
            // 大タイトルは最初のページの項目に載せる。スクロール位置と項目の番号がずれない。
            if first && let Some(label) = sections[index].and_then(|node| node.label()) {
                item = item.child(
                    div()
                        .when(index > 0, |heading| heading.pt_6())
                        .pb_2()
                        .child(self.render_category_heading(label, cx)),
                );
            }
            item = item.child(self.render_page_section(page, first, last, cx));
            items.push(item);
        }
        if items.is_empty() {
            items.push(text(
                TextStyle::BodyMuted,
                self.t("settings.search.empty"),
                cx,
            ));
        } else if self.query.trim().is_empty() {
            items.push(div().pt_6().child(self.render_workspace_info(cx)));
        }
        let on_scroll = cx.listener(|this, _, _, cx| {
            this.sync_page_on_scroll = true;
            cx.notify();
        });
        let content = scroll_items_viewport(
            "settings-content-scroll",
            &self.content_scroll,
            items,
            px(0.0),
            on_scroll,
            cx,
        );

        let narrow = Self::is_narrow(self.body_width.get());
        // トグルは検索欄の左隣に置く。
        let toggle = narrow.then(|| {
            form::search_header_toggle("settings-nav-toggle", cx)
                .debug_selector(|| "settings-nav-toggle".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.nav_open = !this.nav_open;
                    cx.notify();
                }))
        });
        let search_row = form::search_header(
            toggle,
            div()
                .id("settings-search")
                .debug_selector(|| "settings-search".into())
                .child(self.search.clone()),
        )
        .max_w(px(Self::CONTENT_MAX_WIDTH));

        let nav_panel = div().flex_shrink_0().h_full().child(scroll_viewport(
            "settings-nav-scroll",
            ScrollAxis::Vertical,
            &self.nav_scroll,
            nav,
            cx,
        ));
        let content_pane = div()
            .debug_selector(|| "settings-content".into())
            .h_full()
            .max_w(px(Self::BODY_MAX_WIDTH))
            .child(content);
        // 狭いタブでは、トグルでナビと内容を入れ替える。
        let body = if narrow && self.nav_open {
            div()
                .w_full()
                .h_full()
                .flex()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(Self::fade_in(nav_panel.w_full(), "settings-nav-panel"))
        } else if narrow {
            div()
                .w_full()
                .h_full()
                .flex()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(Self::fade_in(
                    content_pane.flex_1().min_w(px(0.0)),
                    "settings-content-panel",
                ))
        } else {
            div()
                .w_full()
                .h_full()
                .flex()
                .gap_6()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(Self::fade_in(
                    nav_panel.w(px(Self::NAV_WIDTH)),
                    "settings-nav-panel",
                ))
                .child(Self::fade_in(
                    content_pane.flex_1().min_w(px(0.0)),
                    "settings-content-panel",
                ))
        };
        div()
            .size_full()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .pt_8()
            .gap_4()
            .child(search_row)
            .child(
                div()
                    .w_full()
                    .max_w(px(Self::CONTENT_MAX_WIDTH))
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    // 行の実幅は組んだ後でしか分からない。狭いタブの判定が
                    // 変わったときだけ次のフレームを要求して組み直す。
                    .on_children_prepainted({
                        let slot = self.body_width.clone();
                        let entity = cx.entity();
                        move |bounds, _, app| {
                            let Some(row) = bounds.first() else {
                                return;
                            };
                            let previous = slot.replace(row.size.width);
                            if Self::is_narrow(previous) != Self::is_narrow(row.size.width) {
                                entity.update(app, |_, cx| cx.notify());
                            }
                        }
                    })
                    .child(body),
            )
    }

    /// ナビツリーを宣言順に描く。表示できる葉を持たない見出しは行ごと省く。
    fn render_category_heading(&self, label: &str, cx: &mut Context<Self>) -> gpui::Div {
        text(TextStyle::Title, self.t(label), cx)
    }

    /// カテゴリのカードに載る1セクション。カードは先頭と末尾だけ角を丸める。
    ///
    /// 機能が独自に組み立てるページは自前の見た目を持つため、カードに載せない。
    fn render_page_section(
        &self,
        page: &'static str,
        first: bool,
        last: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let is_settings = sf_protocol::settings::catalog()
            .page(page)
            .is_some_and(|page| {
                page.content == sf_protocol::settings::SettingPageContent::Settings
            });
        if !is_settings {
            return self.render_page(page, cx);
        }
        div()
            .w_full()
            .min_w(px(0.0))
            .px_4()
            .py_3()
            .bg(theme::colors(cx).surface_raised)
            .when(first, |section| section.rounded_t(tokens::radius::PANEL))
            .when(last, |section| section.rounded_b(tokens::radius::PANEL))
            .child(self.render_page(page, cx))
    }

    /// 開閉する子。開閉した瞬間だけ高さを 0 と実測の間で動かす。
    fn render_page(&self, page_id: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        let catalog = sf_protocol::settings::catalog();
        let declared = catalog.page(page_id);
        if let Some(page) = declared {
            match page.content {
                sf_protocol::settings::SettingPageContent::Feature(
                    sf_protocol::settings::FeaturePage::WebDevices,
                ) => return self.render_web_page(cx),
                sf_protocol::settings::SettingPageContent::Feature(
                    sf_protocol::settings::FeaturePage::Extensions,
                ) => return self.render_extensions_page(cx),
                _ => {}
            }
        }
        let page = declared.or_else(|| catalog.first_page());
        let mut container = div().w_full().min_w(px(0.0)).flex().flex_col().gap_4();
        let Some(page) = page else {
            return container.child(self.t("settings.empty"));
        };
        let heading = text(TextStyle::Heading, self.t(page.label), cx)
            .flex()
            .items_center()
            .gap_1();
        container = container.child(heading);
        let show_page = self.page_heading_matches_search(page);
        let visible_fields = catalog
            .settings_of(page.id)
            .filter(|definition| show_page || self.field_matches_search(definition))
            .collect::<Vec<_>>();
        if !visible_fields.is_empty() {
            let mut sections: Vec<(Option<&'static str>, Vec<&SettingDefinition>)> = Vec::new();
            for definition in visible_fields {
                if let Some((section, fields)) = sections.last_mut()
                    && *section == definition.section
                {
                    fields.push(definition);
                } else {
                    sections.push((definition.section, vec![definition]));
                }
            }
            let mut column = div().w_full().min_w(px(0.0)).flex().flex_col().gap_3();
            for (index, (section, fields)) in sections.into_iter().enumerate() {
                let mut block = div().w_full().min_w(px(0.0)).flex().flex_col().gap_3();
                if index > 0 {
                    block = block.pt_1();
                }
                if let Some(label) = section {
                    block = block.child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::colors(cx).text_secondary)
                            .child(self.t(label)),
                    );
                }
                for definition in fields {
                    block = block.child(self.render_field(definition, cx));
                }
                column = column.child(block);
            }
            container = container.child(column);
        }
        container
    }
}
