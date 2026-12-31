use super::*;

impl Shell {
    pub(super) fn tab_title(&self, position: ZonePosition, tab: &PanelTab) -> String {
        match tab {
            PanelTab::Tool { view, .. } => self
                .feature_registry
                .zone_contributions(position)
                .into_iter()
                .find(|contribution| contribution.view.as_ref() == Some(view))
                .map(|contribution| self.contribution_title(contribution))
                .unwrap_or_else(|| view.as_str().to_owned()),
            PanelTab::Document(document_id) => self
                .session
                .tabs()
                .into_iter()
                .find(|document| document.id == *document_id)
                .map(|document| document.display_name)
                .unwrap_or_else(|| "Document".to_owned()),
        }
    }

    /// Renders scrollable tabs with selection, close, context menu, and drag handlers.
    /// Detached windows omit the tool-add button.
    pub(super) fn render_tool_panel_header(
        &self,
        position: ZonePosition,
        panel: &PanelHost,
        panel_id: &PanelId,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let is_panel_focused = self.shell.focused_panel.as_ref() == Some(panel_id);
        let sidebar_surface = match position {
            ZonePosition::Left => Some(sf_protocol::extension_ui::ChromeSurface::LeftBar),
            ZonePosition::Right => Some(sf_protocol::extension_ui::ChromeSurface::RightBar),
            ZonePosition::Bottom | ZonePosition::Main => None,
        };
        // 2 列表示は左右サイドバーだけ。固定幅 24px のアイコンを 2 列に並べる。
        // 高さが際限なく伸びないよう、上限行数を超えるときは 1 列の横スクロールへ戻す。
        let visible_tabs = panel
            .tabs
            .iter()
            .filter(|tab| self.shell.view_visible(tab))
            .count();
        let grid_items = visible_tabs + usize::from(!self.detached);
        let two_columns = sidebar_surface.is_some()
            && self.shell.chrome.sidebar_columns()
                == sf_protocol::extension_ui::SidebarColumns::Two
            && visible_tabs > 0
            && grid_items.div_ceil(2) <= MAX_SIDEBAR_GRID_ROWS;
        // 同じ Zone の分割パネルでバー項目を重複して描画しない。
        let show_sidebar_chrome = sidebar_surface.is_some()
            && self.shell.layout.first_panel_in_zone(position).as_ref() == Some(panel_id);
        let scroll_state = self.scroll_states.panel_tabs(panel_id);
        let max_offset = sf_ui_kit::gpui_compat::max_offset(&scroll_state.handle());
        let offset = scroll_state.handle().offset();
        let has_overflow = max_offset.width > px(0.0);
        let show_right_gradient = has_overflow && -offset.x < max_offset.width - px(1.0);
        let show_left_gradient = has_overflow && -offset.x > px(1.0);

        let mut tab_items: Vec<gpui::AnyElement> = panel
            .tabs
            .iter()
            .filter(|tab| self.shell.view_visible(tab))
            .enumerate()
            .map(|(index, tab)| {
                self.render_tab_item(
                    super::panel_tabs_items::TabRender {
                        position,
                        panel,
                        panel_id,
                        index,
                        tab,
                        is_panel_focused,
                        two_columns,
                        sidebar_surface,
                    },
                    cx,
                )
            })
            .collect();

        if !has_overflow && !self.detached && !two_columns {
            tab_items.push(
                add_tool_button(panel_id, "inline", &self.tool_picker_trigger_bounds, cx)
                    .into_any_element(),
            );
        }

        let mut grid_rows = 0;
        let tab_container = if two_columns {
            if !self.detached {
                tab_items.push(
                    add_tool_button(panel_id, "grid", &self.tool_picker_trigger_bounds, cx)
                        .h(px(22.0))
                        .into_any_element(),
                );
            }
            // 1 列目へ上から詰め、あふれた分を 2 列目へ置く（列優先）。
            let rows = tab_items.len().div_ceil(2);
            grid_rows = rows;
            let mut columns = [Vec::new(), Vec::new()];
            for (index, item) in tab_items.into_iter().enumerate() {
                let column = usize::from(index >= rows);
                columns[column].push(item);
            }
            let mut grid = div()
                .w(px(50.0))
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(2.0));
            for column in columns {
                grid = grid.child(
                    div()
                        .w(px(24.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(2.0))
                        .children(column),
                );
            }
            div().flex_shrink_0().child(grid)
        } else {
            let mut container = div()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .items_center()
                .child(
                    scroll_viewport(
                        ElementId::Name(format!("panel-tabs-{}", panel_id.as_str()).into()),
                        ScrollAxis::Horizontal,
                        &scroll_state,
                        div()
                            .flex()
                            .items_center()
                            .gap(tokens::spacing::XS)
                            .children(tab_items),
                        cx,
                    )
                    .flex_1()
                    .min_w(px(0.0)),
                );

            if show_left_gradient {
                container =
                    container.child(div().absolute().top_0().bottom_0().left_0().w(px(20.0)).bg(
                        gpui::linear_gradient(
                            270.0,
                            gpui::linear_color_stop(gpui::rgba(0x00000000), 0.0),
                            gpui::linear_color_stop(theme::colors(cx).surface_panel, 1.0),
                        ),
                    ));
            }

            if show_right_gradient {
                container = container.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(px(20.0))
                        .bg(gpui::linear_gradient(
                            90.0,
                            gpui::linear_color_stop(gpui::rgba(0x00000000), 0.0),
                            gpui::linear_color_stop(theme::colors(cx).surface_panel, 1.0),
                        )),
                );
            }
            container
        };

        let header_debug = match position {
            ZonePosition::Left => "panel-header-left",
            ZonePosition::Right => "panel-header-right",
            ZonePosition::Bottom => "panel-header-bottom",
            ZonePosition::Main => "panel-header-main",
        };
        let mut header =
            sf_ui_kit::components::panel_header().debug_selector(move || header_debug.into());
        if two_columns {
            let rows = grid_rows.max(1) as f32;
            header = header.h(px(rows * 22.0 + (rows - 1.0) * 2.0 + 6.0));
        }
        if show_sidebar_chrome && let Some(surface) = sidebar_surface {
            let has_slot = |region| {
                self.customize_open || !self.shell.chrome.slots(surface, region).is_empty()
            };
            let regions = [
                sf_protocol::extension_ui::ChromeRegion::Start,
                sf_protocol::extension_ui::ChromeRegion::Center,
            ];
            for region in regions {
                if has_slot(region) {
                    header = header.child(self.render_chrome_region(surface, region, cx));
                }
            }
        }
        header = header.child(tab_container);
        if show_sidebar_chrome
            && let Some(surface) = sidebar_surface
            && (self.customize_open
                || !self
                    .shell
                    .chrome
                    .slots(surface, sf_protocol::extension_ui::ChromeRegion::End)
                    .is_empty())
        {
            header = header.child(self.render_chrome_region(
                surface,
                sf_protocol::extension_ui::ChromeRegion::End,
                cx,
            ));
        }
        let context_panel = panel_id.clone();
        header = header.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.open_panel_context(context_panel.clone(), event.position, cx);
            }),
        );
        header.when(has_overflow && !self.detached && !two_columns, |bar| {
            bar.child(add_tool_button(
                panel_id,
                "fixed",
                &self.tool_picker_trigger_bounds,
                cx,
            ))
        })
    }
}

/// 左右サイドバーの 2 列グリッドで許す最大行数。超えるときは 1 列へ戻す。
const MAX_SIDEBAR_GRID_ROWS: usize = 4;

/// タブ列へ足す「ツールを開く」ボタン。`cx` の借用を保持しないよう関数へ切り出す。
fn add_tool_button(
    panel_id: &PanelId,
    id_suffix: &'static str,
    trigger_bounds: &std::rc::Rc<RefCell<HashMap<String, gpui::Bounds<gpui::Pixels>>>>,
    cx: &mut Context<Shell>,
) -> gpui::Div {
    let target = panel_id.clone();
    let button = div()
        .id(ElementId::Name(
            format!("open-tool-{}-{id_suffix}", panel_id.as_str()).into(),
        ))
        .flex_shrink_0()
        .w(px(24.0))
        .h(tokens::size::TAB_HEIGHT)
        .rounded(tokens::radius::CONTROL)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(18.0))
        .text_color(theme::colors(cx).text_secondary)
        .cursor(CursorStyle::PointingHand)
        .hover(|style| {
            style
                .bg(theme::colors(cx).surface_hover)
                .text_color(theme::colors(cx).text_primary)
        })
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.open_tool_picker(target.clone(), event.position(), window, cx);
        }))
        .child("+");
    let store = trigger_bounds.clone();
    let key = PickerTarget::Panel(panel_id.clone()).trigger_key();
    div()
        .flex_shrink_0()
        .on_children_prepainted(move |bounds, _, _| {
            if let Some(rect) = bounds.first() {
                store.borrow_mut().insert(key.clone(), *rect);
            }
        })
        .child(button)
}
