use super::*;

impl SettingsFeature {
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
    pub(in crate::view::features::settings) fn is_narrow(width: gpui::Pixels) -> bool {
        width > px(0.0) && width < Self::NAV_BREAKPOINT
    }

    pub(in crate::view::features::settings) fn render_nav(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let visible = self.visible_pages();
        let mut rows: Vec<AnyElement> = Vec::new();
        self.render_nav_nodes(
            sf_protocol::settings::catalog().nav(),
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

    pub(super) fn nav_branch_row(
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
        let selected_focused = selected
            && sf_ui_kit::focus_scope::is_view_focused(
                crate::view::features::id::VIEW_SETTINGS,
                cx,
            );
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
                    .hover(move |style| style.bg(colors.surface_hover))
                    .child(if expanded {
                        Self::rotated_icon(
                            IconName::ChevronRight,
                            tokens::size::ICON_SM,
                            &chevron_open,
                            0.0,
                            90.0,
                        )
                    } else {
                        Self::rotated_icon(
                            IconName::ChevronRight,
                            tokens::size::ICON_SM,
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
                        slot.child(Icon::new(icon).size(tokens::size::ICON_MD).color(
                            if selected_focused {
                                colors.accent_on_accent
                            } else {
                                colors.text_secondary
                            },
                        ))
                    }),
            )
            .child(div().whitespace_nowrap().child(label))
    }
}
