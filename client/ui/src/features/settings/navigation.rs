use super::*;
use crate::components::{
    Icon, IconName, ScrollAxis, scroll_items_viewport, scroll_viewport, selectable_row,
};
use client_ui_kit::{theme, tokens};
use gpui::{Animation, AnimationExt, AnyElement, Context, div, px};
use protocol_types::settings::{
    OptionSource, SettingControl, SettingDefinition, SettingNode, SettingNodeKind, SettingPage,
};

/// 行の下に表示できる葉があるか。無ければ行ごと描かない。
fn has_visible_page(node: &SettingNode, visible: &[&'static str]) -> bool {
    match node.kind {
        SettingNodeKind::Branch { children, .. } => children
            .iter()
            .any(|child| has_visible_page(child, visible)),
        SettingNodeKind::Page { page } => visible.contains(&page),
    }
}

/// 行の下にある、最初に表示できる葉。
fn first_visible_page(node: &SettingNode, visible: &[&'static str]) -> Option<&'static str> {
    match node.kind {
        SettingNodeKind::Branch { children, .. } => children
            .iter()
            .find_map(|child| first_visible_page(child, visible)),
        SettingNodeKind::Page { page } => visible.contains(&page).then_some(page),
    }
}

impl SettingsFeature {
    /// ナビの幅。行の枠と文字が収まる最小限に抑え、右ペインへ幅を回す。
    const NAV_WIDTH: f32 = 165.0;
    /// これより狭いタブでは、左のナビを畳んでトグルで開かせる。
    const NAV_BREAKPOINT: gpui::Pixels = px(560.0);
    /// 行の枠幅。シェブロン枠とアイコン枠を同じ幅にして、アイコンが無い行でも列を揃える。
    const NAV_SLOT: f32 = 16.0;
    /// 1段ぶんのインデント。枠幅と枠間の余白の合計にそろえる。
    const NAV_INDENT: f32 = 20.0;

    pub(super) fn select_page(&mut self, page: &'static str, cx: &mut Context<Self>) {
        self.nav_selected = None;
        if let Some(index) = self
            .visible_pages()
            .iter()
            .position(|candidate| *candidate == page)
        {
            self.content_scroll.handle().scroll_to_top_of_item(index);
            self.pending_scroll = true;
        }
        // 狭いタブでは選んだらナビを閉じ、内容に戻る。
        if Self::is_narrow(self.body_width.get()) {
            self.nav_open = false;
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
        self.nav_selected = None;
        if protocol_types::settings::catalog()
            .page(page)
            .and_then(|page| page.on_open)
            == Some(protocol_types::settings::PageAction::RefreshWeb)
        {
            self.web_request(WebOperation::Refresh, cx);
        }
        true
    }

    /// 親を選ぶ。子は先頭の表示ページを開き、選択の印は親に置く。
    pub(super) fn select_branch(
        &mut self,
        branch: &'static str,
        page: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.select_page(page, cx);
        self.nav_selected = Some(branch);
        cx.notify();
    }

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

    fn page_heading_matches_search(&self, page: &SettingPage) -> bool {
        let mut fields = protocol_types::settings::catalog()
            .nav_path(page.id)
            .iter()
            .filter_map(|node| node.label().map(|label| self.t(label)))
            .collect::<Vec<_>>();
        fields.push(self.t(page.label));
        fields.push(page.description.map(|key| self.t(key)).unwrap_or_default());
        self.matches_search(&fields)
    }

    /// 切り替わりで現れる側を軽くフェードさせる。
    fn fade_in(element: gpui::Div, id: &str) -> impl IntoElement {
        element.with_animation(
            gpui::ElementId::Name(id.to_owned().into()),
            Animation::new(std::time::Duration::from_millis(120)),
            |element, delta| element.opacity(delta),
        )
    }

    /// アイコンを `from_deg` 度から `to_deg` 度へ回す。開閉の変わり目に一度だけ動く。
    ///
    /// `Icon::with_rotation` はラジアンを取るので、ここで度から直す。
    fn rotated_icon(
        name: IconName,
        size: gpui::Pixels,
        id: &str,
        from_deg: f32,
        to_deg: f32,
    ) -> impl IntoElement {
        Icon::new(name).size(size).with_animation(
            gpui::ElementId::Name(id.to_owned().into()),
            Animation::new(std::time::Duration::from_millis(180)).with_easing(gpui::ease_in_out),
            move |icon, delta| {
                icon.with_rotation((from_deg + (to_deg - from_deg) * delta).to_radians())
            },
        )
    }

    /// 幅が測れるまでは広い側として組む。狭いタブではナビを畳む。
    fn is_narrow(width: gpui::Pixels) -> bool {
        width > px(0.0) && width < Self::NAV_BREAKPOINT
    }

    pub(super) fn render_settings_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let workspace_info = self
            .root
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| self.t("settings.no-workspace"));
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
            items.push(
                div()
                    .pt_6()
                    .child(self.render_workspace_info(cx, workspace_info)),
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
            px(0.0),
            on_scroll,
            cx,
        );

        let narrow = Self::is_narrow(self.body_width.get());
        // トグルは検索欄の左隣に置く。
        let mut search_row = div()
            .w_full()
            .max_w(px(880.0))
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
                    .max_w(px(880.0))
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
    fn render_nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible_pages();
        let mut rows: Vec<AnyElement> = Vec::new();
        self.render_nav_nodes(
            protocol_types::settings::catalog().nav(),
            0.0,
            &visible,
            &mut rows,
            cx,
        );
        div()
            .id("main-settings-nav")
            .debug_selector(|| "main-settings-nav".into())
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .children(rows)
    }

    fn render_nav_nodes(
        &self,
        nodes: &'static [SettingNode],
        depth: f32,
        visible: &[&'static str],
        rows: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        for node in nodes.iter().filter(|node| has_visible_page(node, visible)) {
            if node.separator_before && !rows.is_empty() {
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
            match node.kind {
                SettingNodeKind::Branch {
                    id,
                    label,
                    icon,
                    children,
                } => {
                    let expanded = !self.collapsed.contains(id);
                    rows.push(
                        self.nav_branch_row(id, icon, self.t(label), depth, expanded, cx)
                            .when_some(first_visible_page(node, visible), |row, page| {
                                row.on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_branch(id, page, cx);
                                }))
                            })
                            .into_any_element(),
                    );
                    let mut nested: Vec<AnyElement> = Vec::new();
                    self.render_nav_nodes(children, depth + 1.0, visible, &mut nested, cx);
                    if !nested.is_empty() {
                        rows.push(self.nav_children(id, nested));
                    }
                }
                SettingNodeKind::Page { page } => {
                    if let Some(page) = protocol_types::settings::catalog().page(page) {
                        rows.push(self.nav_leaf_row(page, depth, cx).into_any_element());
                    }
                }
            }
        }
    }

    /// 右ペインの大タイトル。左の見出し行に対応し、その先頭ページの上に付く。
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

    /// 折りたたみ中の子は描かない。開いたときは少し遅れて現れる。
    /// 開閉する子。開閉した瞬間だけ高さを 0 と実測の間で動かす。
    fn nav_children(&self, id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
        let expanded = !self.collapsed.contains(id);
        let height = self.nav_heights.borrow().get(id).copied();
        let motion = self.nav_motion.borrow().get(id).copied();
        let heights = self.nav_heights.clone();
        let rows = div().flex().flex_col().flex_shrink_0().children(rows);
        let container = div()
            .items_start()
            // 中身の高さが下限になって縮まないので、0 まで縮められるようにする。
            .min_h(px(0.0))
            .flex_shrink_0()
            .overflow_hidden()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(inner) = bounds.first()
                    && inner.size.height > px(0.0)
                {
                    heights.borrow_mut().insert(id, inner.size.height);
                }
            })
            .child(rows);
        let height = match (height, expanded) {
            (Some(height), true) => f32::from(height),
            (Some(_), false) => 0.0,
            // まだ測れていなければ隠さず、そのまま出す。
            (None, _) => return container.into_any_element(),
        };
        let Some(motion) = motion else {
            return container.h(px(height)).into_any_element();
        };
        container
            .with_animation(
                gpui::ElementId::Name(format!("{id}-children-{}", motion.nonce).into()),
                Animation::new(std::time::Duration::from_millis(180))
                    .with_easing(gpui::ease_in_out),
                move |element, delta| {
                    element.h(px(motion.from + (motion.to - motion.from) * delta))
                },
            )
            .into_any_element()
    }

    /// 開閉を始めたことを覚えておく。高さは実測値を使う。
    fn start_nav_motion(&mut self, id: &'static str, opening: bool) {
        let height = self.nav_heights.borrow().get(id).copied();
        let Some(height) = height else {
            self.nav_motion.borrow_mut().remove(id);
            return;
        };
        let height = f32::from(height);
        let (from, to) = if opening {
            (0.0, height)
        } else {
            (height, 0.0)
        };
        let nonce = self.nav_motion_nonce.get() + 1;
        self.nav_motion_nonce.set(nonce);
        self.nav_motion
            .borrow_mut()
            .insert(id, NavMotion { nonce, from, to });
    }

    /// 行の共通部分。深さぶんだけ左を空けて段を揃える。
    fn nav_row(
        &self,
        id: &'static str,
        depth: f32,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        // 選択中はタブやファイルと同じ青系で示す。枠は常に置いて、選んでも幅を変えない。
        selectable_row(gpui::ElementId::Name(id.into()), selected, cx)
            .h(px(27.0))
            .flex_shrink_0()
            .pl(px(6.0 + depth * Self::NAV_INDENT))
            .pr(tokens::spacing::XS)
            .border_1()
            .border_color(if selected {
                colors.button_border_focused
            } else {
                gpui::rgba(0x00000000)
            })
            .when(selected, |row| row.bg(colors.button_background_focused))
            .flex()
            .items_center()
            .text_size(tokens::typography::FONT_SM)
            .text_color(colors.text_primary)
    }

    /// 見出し行。開閉のシェブロン枠・アイコン枠・ラベルの3列。
    fn nav_branch_row(
        &self,
        id: &'static str,
        icon: &'static str,
        label: String,
        depth: f32,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let slot = px(Self::NAV_SLOT);
        let chevron_open = format!("{id}-chevron-open");
        let chevron_close = format!("{id}-chevron-close");
        let selected = self.nav_selected == Some(id);
        self.nav_row(id, depth, selected, cx)
            .debug_selector(move || format!("settings-nav-branch-{id}"))
            .child(
                div()
                    .id(gpui::ElementId::Name(format!("{id}-toggle").into()))
                    .debug_selector(move || format!("settings-nav-branch-toggle-{id}"))
                    .size(slot)
                    .mr(tokens::spacing::XS)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(tokens::radius::CONTROL)
                    .hover(move |style| style.bg(colors.button_background_hover))
                    .child(if expanded {
                        Self::rotated_icon(
                            IconName::ChevronRight,
                            px(12.0),
                            &chevron_open,
                            0.0,
                            90.0,
                        )
                    } else {
                        Self::rotated_icon(
                            IconName::ChevronRight,
                            px(12.0),
                            &chevron_close,
                            90.0,
                            0.0,
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // 開閉だけ。行の選択へ伝えない。
                        cx.stop_propagation();
                        this.toggle_nav(id, cx);
                    })),
            )
            .child(
                div()
                    .size(slot)
                    .mr(tokens::spacing::XS)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(IconName::for_settings(icon), |slot, icon| {
                        slot.child(Icon::new(icon).size(px(16.0)))
                    }),
            )
            .child(div().whitespace_nowrap().child(label))
    }

    /// 葉の行。アイコン枠を持たないので、シェブロン枠の次がそのままラベルになる。
    fn nav_leaf_row(
        &self,
        page: &'static SettingPage,
        depth: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let selected = self.nav_selected.is_none() && page.id == self.page;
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
        self.nav_row(id, depth, selected, cx)
            .child(
                div()
                    .size(px(Self::NAV_SLOT))
                    .mr(tokens::spacing::XS)
                    .flex_shrink_0(),
            )
            .child(div().whitespace_nowrap().child(self.t(page.label)))
            .when_some(debug, |row, debug| row.debug_selector(move || debug.into()))
            .when(page.on_open.is_some(), |row| row.focusable())
            .on_click(cx.listener(move |this, _, _, cx| this.select_page(id, cx)))
    }

    fn toggle_nav(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let opening = self.collapsed.remove(id);
        if !opening {
            self.collapsed.insert(id);
        }
        self.start_nav_motion(id, opening);
        cx.notify();
    }

    /// 右の現在ページが変わったとき、左の該当する見出しを開く。
    pub(super) fn reveal_page(&mut self, page: &'static str) {
        for node in protocol_types::settings::catalog().nav_path(page) {
            if let Some(id) = node.branch_id() {
                self.collapsed.remove(id);
                self.nav_motion.borrow_mut().remove(id);
            }
        }
    }

    fn render_page(&self, page_id: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        let catalog = protocol_types::settings::catalog();
        if let Some(page) = catalog.page(page_id) {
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
        let page = catalog.page(page_id).or_else(|| catalog.first_page());
        let mut container = div().w_full().min_w(px(0.0)).flex().flex_col().gap_4();
        let Some(page) = page else {
            return container.child(self.t("settings.empty"));
        };
        let mut heading = div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::colors(cx).text_primary)
            .child(self.t(page.label));
        if let Some(description) = page.description {
            heading = heading.child(self.render_description_hint(page.id, description, cx));
        }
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
