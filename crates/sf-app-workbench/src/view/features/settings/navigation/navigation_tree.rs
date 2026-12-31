use super::*;
use crate::view::components::separator;

impl SettingsFeature {
    /// 設定本体の桁割り。ナビ 200 + 間隔 24 + 本文 500 = 724 を 1 つの幅として扱う。
    pub(in crate::view::features::settings) const NAV_WIDTH: f32 = 200.0;
    /// これより狭いタブでは、左のナビを畳んでトグルで開かせる。
    pub(super) const NAV_BREAKPOINT: gpui::Pixels = px(560.0);
    /// 行の枠幅。シェブロン枠とアイコン枠を同じ幅にして、アイコンが無い行でも列を揃える。
    pub(super) const NAV_SLOT: f32 = 16.0;
    /// 1段ぶんのインデント。枠幅と枠間の余白の合計にそろえる。
    pub(super) const NAV_INDENT: f32 = 20.0;
    /// 検索欄と本文の最大幅。ナビ 200 + 間隔 24 + 本文 500。
    pub(in crate::view::features::settings) const CONTENT_MAX_WIDTH: f32 = 724.0;
    /// 本文だけの最大幅。
    pub(in crate::view::features::settings) const BODY_MAX_WIDTH: f32 = 500.0;
    /// ナビの 1 行の高さ。
    pub(super) const NAV_ROW_HEIGHT: f32 = 27.0;
    /// ナビの行の左余白（字下げを除く）。
    pub(super) const NAV_ROW_INSET: f32 = 6.0;

    pub(in crate::view::features::settings) fn select_page(
        &mut self,
        page: &'static str,
        cx: &mut Context<Self>,
    ) {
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
    pub(in crate::view::features::settings) fn activate_page(
        &mut self,
        page: &'static str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.page == page {
            return false;
        }
        self.page = page;
        self.nav_selected = None;
        if sf_protocol::settings::catalog()
            .page(page)
            .and_then(|page| page.on_open)
            == Some(sf_protocol::settings::PageAction::RefreshWeb)
        {
            self.web_request(WebOperation::Refresh, cx);
        }
        true
    }

    /// 親を選ぶ。子は先頭の表示ページを開き、選択の印は親に置く。
    pub(in crate::view::features::settings) fn select_branch(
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
    pub(in crate::view::features::settings) fn fade_in(
        element: gpui::Div,
        id: &str,
    ) -> impl IntoElement {
        element.with_animation(
            gpui::ElementId::Name(id.to_owned().into()),
            Animation::new(std::time::Duration::from_millis(120)),
            |element, delta| element.opacity(delta),
        )
    }

    /// アイコンを `from_deg` 度から `to_deg` 度へ回す。開閉の変わり目に一度だけ動く。
    ///
    /// `Icon::with_rotation` はラジアンを取るので、ここで度から直す。
    pub(super) fn render_nav_nodes(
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
                rows.push(separator(cx).mx_2().into_any_element());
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
                    if let Some(page) = sf_protocol::settings::catalog().page(page) {
                        rows.push(self.nav_leaf_row(page, depth, cx).into_any_element());
                    }
                }
            }
        }
    }

    /// 右ペインの大タイトル。左の見出し行に対応し、その先頭ページの上に付く。
    pub(super) fn nav_children(&self, id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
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
    pub(super) fn start_nav_motion(&mut self, id: &'static str, opening: bool) {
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
    pub(super) fn nav_row(
        &self,
        id: &'static str,
        depth: f32,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let selected_focused = selected
            && sf_ui_kit::focus_scope::is_view_focused(
                crate::view::features::id::VIEW_SETTINGS,
                cx,
            );
        selectable_row(gpui::ElementId::Name(id.into()), selected, cx)
            .h(px(Self::NAV_ROW_HEIGHT))
            .flex_shrink_0()
            .pl(px(Self::NAV_ROW_INSET + depth * Self::NAV_INDENT))
            .pr(tokens::spacing::XS)
            .border_1()
            .border_color(gpui::rgba(0x00000000))
            .when(selected_focused, |row| row.bg(colors.accent_base))
            .when(selected && !selected_focused, |row| {
                row.bg(colors.selection_row)
            })
            .flex()
            .items_center()
            .gap(tokens::spacing::XS)
            .rounded(tokens::radius::CONTROL)
            .text_size(tokens::typography::FONT_SM)
            .text_color(if selected_focused {
                colors.accent_on_accent
            } else {
                colors.text_primary
            })
    }
}
