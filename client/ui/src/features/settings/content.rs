use super::*;
use crate::components::{Icon, IconName, ScrollAxis, scroll_items_viewport, scroll_viewport};
use client_ui_kit::{theme, tokens};
use gpui::{Context, div, px};

impl SettingsFeature {
    pub(super) fn render_settings_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let nav = self.render_nav(cx).into_any_element();
        let catalog = protocol_types::settings::catalog();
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
            items.push(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(self.t("settings.search.empty")),
            );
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
        let mut search_row = div()
            .w_full()
            .max_w(px(Self::CONTENT_MAX_WIDTH))
            .flex()
            .items_center()
            .gap_2();
        if narrow {
            search_row = search_row.child(
                div()
                    .id("settings-nav-toggle")
                    .debug_selector(|| "settings-nav-toggle".into())
                    .size(px(28.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(tokens::radius::CONTROL)
                    .cursor_pointer()
                    .text_color(theme::colors(cx).text_secondary)
                    .hover(|style| style.bg(theme::colors(cx).button_background_hover))
                    .child(Icon::new(IconName::PanelLeft).size(px(16.0)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.nav_open = !this.nav_open;
                        cx.notify();
                    })),
            );
        }
        let search_row = search_row.child(
            div()
                .id("settings-search")
                .debug_selector(|| "settings-search".into())
                .flex_1()
                .min_w(px(0.0))
                .child(self.search.clone()),
        );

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
            .when(narrow, |root| root.px_2())
            .when(!narrow, |root| root.px_4())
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
        div()
            .text_size(px(20.0))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme::colors(cx).text_primary)
            .child(self.t(label))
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
        let is_settings = protocol_types::settings::catalog()
            .page(page)
            .is_some_and(|page| {
                page.content == protocol_types::settings::SettingPageContent::Settings
            });
        if !is_settings {
            return self.render_page(page, cx);
        }
        div()
            .w_full()
            .min_w(px(0.0))
            .px_4()
            .py_3()
            .bg(theme::colors(cx).background_tertiary)
            .when(first, |section| section.rounded_t(px(8.0)))
            .when(last, |section| section.rounded_b(px(8.0)))
            .child(self.render_page(page, cx))
    }

    /// 開閉する子。開閉した瞬間だけ高さを 0 と実測の間で動かす。
    fn render_page(&self, page_id: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        let catalog = protocol_types::settings::catalog();
        let declared = catalog.page(page_id);
        if let Some(page) = declared {
            match page.content {
                protocol_types::settings::SettingPageContent::Feature(
                    protocol_types::settings::FeaturePage::WebDevices,
                ) => return self.render_web_page(cx),
                protocol_types::settings::SettingPageContent::Feature(
                    protocol_types::settings::FeaturePage::Extensions,
                ) => return self.render_extensions_page(cx),
                _ => {}
            }
        }
        let page = declared.or_else(|| catalog.first_page());
        let mut container = div().w_full().min_w(px(0.0)).flex().flex_col().gap_4();
        let Some(page) = page else {
            return container.child(self.t("settings.empty"));
        };
        let heading = div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::colors(cx).text_primary)
            .child(self.t(page.label));
        container = container.child(heading);
        let show_page = self.page_heading_matches_search(page);
        let fields = catalog
            .settings_of(page.id)
            .filter(|definition| show_page || self.field_matches_search(definition))
            .map(|definition| self.render_field(definition, cx))
            .collect::<Vec<_>>();
        if !fields.is_empty() {
            container = container.child(div().w_full().flex().flex_col().gap_3().children(fields));
        }
        container
    }
}
