use super::*;
use crate::components::{Icon, IconName, selectable_row};
use client_ui_kit::{theme, tokens};
use gpui::{Animation, AnimationExt, AnyElement, Context, div, px};
use protocol_types::settings::{SettingNode, SettingNodeKind, SettingPage};

/// 行の下にある、最初に表示できる葉。無ければ行ごと描かない。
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
    pub(super) const NAV_WIDTH: f32 = 165.0;
    /// これより狭いタブでは、左のナビを畳んでトグルで開かせる。
    const NAV_BREAKPOINT: gpui::Pixels = px(560.0);
    /// 行の枠幅。シェブロン枠とアイコン枠を同じ幅にして、アイコンが無い行でも列を揃える。
    const NAV_SLOT: f32 = 16.0;
    /// 1段ぶんのインデント。枠幅と枠間の余白の合計にそろえる。
    const NAV_INDENT: f32 = 20.0;
    /// 検索欄と本文の最大幅。広い窓で行が間延びしないようにする。
    pub(super) const CONTENT_MAX_WIDTH: f32 = 880.0;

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

    /// 切り替わりで現れる側を軽くフェードさせる。
    pub(super) fn fade_in(element: gpui::Div, id: &str) -> impl IntoElement {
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
    pub(super) fn is_narrow(width: gpui::Pixels) -> bool {
        width > px(0.0) && width < Self::NAV_BREAKPOINT
    }

    pub(super) fn render_nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
        for node in nodes {
            let Some(first) = first_visible_page(node, visible) else {
                continue;
            };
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
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.select_branch(id, first, cx)
                                }),
                            )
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

    /// スクロールで今のページが変わったときの反映。
    ///
    /// ページを開く動作（`on_open`）は動かさない。選んだ操作ではないため。
    pub(super) fn follow_page(&mut self, page: &'static str) {
        self.page = page;
        self.nav_selected = None;
        self.reveal_page(page);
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
}
