use super::*;

impl SettingsFeature {
    /// 葉の行。アイコン枠を持たないので、シェブロン枠の次がそのままラベルになる。
    pub(super) fn nav_leaf_row(
        &self,
        page: &'static SettingPage,
        depth: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let selected = self.nav_selected.is_none() && page.id == self.page;
        let id = page.id;
        let debug = match page.content {
            sf_protocol::settings::SettingPageContent::Feature(
                sf_protocol::settings::FeaturePage::WebDevices,
            ) => Some("settings-host-web"),
            sf_protocol::settings::SettingPageContent::Feature(
                sf_protocol::settings::FeaturePage::Extensions,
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

    pub(super) fn toggle_nav(&mut self, id: &'static str, cx: &mut Context<Self>) {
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
    pub(in crate::view::features::settings) fn follow_page(&mut self, page: &'static str) {
        self.page = page;
        self.nav_selected = None;
        self.reveal_page(page);
    }

    /// 右の現在ページが変わったとき、左の該当する見出しを開く。
    pub(in crate::view::features::settings) fn reveal_page(&mut self, page: &'static str) {
        for node in sf_protocol::settings::catalog().nav_path(page) {
            if let Some(id) = node.branch_id() {
                self.collapsed.remove(id);
                self.nav_motion.borrow_mut().remove(id);
            }
        }
    }
}
