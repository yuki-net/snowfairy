use super::*;
use crate::main::chrome_menu::chrome_menu_handler;
use client_ui_kit::components::{ButtonSize, button};
use protocol_types::extension_ui::ChromeSurface;

/// レールのセルはヘッダーのアイコンボタンと同じ正方形。列間だけ余白を置き、
/// 左端（右パネルは右端）はパネルやアプリアイコンの左端へ揃える。
/// パネルとの間にはヘッダーと同じ内側の余白を空ける。
const RAIL_GAP: f32 = 2.0;

fn rail_cell_size() -> f32 {
    f32::from(tokens::size::HEADER_BUTTON)
}

fn rail_inner_padding() -> f32 {
    f32::from(tokens::spacing::GAP)
}

impl Shell {
    /// パネルの外側に出すタブ列の幅。`None` のときは 0 で、レールを描かない。
    pub(super) fn sidebar_rail_width(&self, position: ZonePosition) -> f32 {
        if !matches!(position, ZonePosition::Left | ZonePosition::Right) {
            return 0.0;
        }
        match self.shell.chrome.rail_columns(position).count() {
            0 => 0.0,
            columns => {
                let columns = columns as f32;
                columns * rail_cell_size() + (columns - 1.0) * RAIL_GAP + rail_inner_padding()
            }
        }
    }

    /// パネルの無い面へ出す空のレール。「＋」でツールを開くとパネルができる。
    pub(super) fn render_empty_sidebar_rail(
        &self,
        position: ZonePosition,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let surface = match position {
            ZonePosition::Left => ChromeSurface::LeftBar,
            _ => ChromeSurface::RightBar,
        };
        let add = div()
            .id(ElementId::Name(
                format!("open-tool-empty-rail-{position:?}").into(),
            ))
            .flex_shrink_0()
            .size(px(24.0))
            .rounded(tokens::radius::CONTROL)
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme::colors(cx).text_secondary)
            .cursor(CursorStyle::PointingHand)
            .hover(|style| {
                style
                    .bg(theme::colors(cx).button_background_hover)
                    .text_color(theme::colors(cx).text_primary)
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.request_zone_open(position, true, cx);
                this.open_empty_zone_picker(position, event.position(), window, cx);
            }))
            .child("+");
        let grid = div()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(RAIL_GAP))
            .child(
                div()
                    .w(tokens::size::HEADER_BUTTON)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(RAIL_GAP))
                    .child(add),
            );

        div()
            .id(ElementId::Name(
                format!("sidebar-rail-empty-{:?}", position).into(),
            ))
            .debug_selector({
                let id = format!("sidebar-rail-empty-{:?}", position);
                move || id.clone()
            })
            .flex_shrink_0()
            .h_full()
            .pt(px(3.0))
            // 内側（パネル側）だけ、ヘッダーと同じ余白を空ける。
            .when(position == ZonePosition::Left, |rail| {
                rail.pr(px(rail_inner_padding()))
            })
            .when(position == ZonePosition::Right, |rail| {
                rail.pl(px(rail_inner_padding()))
            })
            .child(grid)
            .on_mouse_down(MouseButton::Right, chrome_menu_handler(surface, cx))
    }

    /// 左右パネルの外側へ、タブをアイコンで縦に並べたレールを描く。
    ///
    /// 列優先で上から詰め、あふれた分を 2 列目へ置く。末尾にツールを開く「＋」を足す。
    pub(super) fn render_sidebar_rail(
        &self,
        position: ZonePosition,
        panel_id: &PanelId,
        panel: &PanelHost,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let columns = self.shell.chrome.rail_columns(position).count().max(1);
        let surface = match position {
            ZonePosition::Left => ChromeSurface::LeftBar,
            _ => ChromeSurface::RightBar,
        };
        let mut items: Vec<gpui::AnyElement> = panel
            .tabs
            .iter()
            .filter(|tab| self.shell.view_visible(tab))
            .enumerate()
            .map(|(index, tab)| {
                let label = self.tab_title(position, tab);
                let active = self.shell.visible_active(panel) == Some(tab);
                let tool_icon = tab.view_id().and_then(|view| {
                    self.feature_registry
                        .zone_contributions(position)
                        .into_iter()
                        .find(|contribution| contribution.view.as_ref() == Some(view))
                        .map(|contribution| IconName::for_tool(contribution.icon.as_str()))
                });
                let file_icon = match tab {
                    PanelTab::Document(document_id) => self
                        .session
                        .tabs()
                        .into_iter()
                        .find(|document| document.id == *document_id)
                        .map(|document| {
                            crate::file_display::display_info(
                                document
                                    .path
                                    .as_deref()
                                    .unwrap_or_else(|| std::path::Path::new("")),
                                FileEntryKind::File,
                                &self.languages,
                            )
                            .icon
                        }),
                    PanelTab::Tool { .. } => None,
                };
                let tooltip_label = label.clone();
                let select_panel = panel_id.clone();
                let select_tab = tab.clone();
                let context_panel = panel_id.clone();
                let context_tab = tab.clone();
                let content: gpui::AnyElement = if let Some(icon) = file_icon {
                    client_ui_kit::components::FileIcon::new(icon)
                        .size(px(14.0))
                        .into_any_element()
                } else if let Some(icon) = tool_icon {
                    client_ui_kit::components::Icon::new(icon)
                        .size(px(16.0))
                        .into_any_element()
                } else {
                    div()
                        .text_size(tokens::typography::FONT_XS)
                        .text_color(theme::colors(cx).text_secondary)
                        .child(label.chars().next().unwrap_or('•').to_string())
                        .into_any_element()
                };
                // ヘッダーのアイコンボタンと同じコントロール面・同じ正方形に揃える。
                let cell = button(
                    ElementId::Name(format!("rail-tab-{}-{index}", panel_id.as_str()).into()),
                    content,
                    ButtonSize::Md,
                    cx,
                )
                .debug_selector({
                    let id = format!("rail-tab-{}-{index}", panel_id.as_str());
                    move || id.clone()
                })
                .w(tokens::size::HEADER_BUTTON)
                .when(active, |cell| {
                    cell.bg(theme::colors(cx).button_background_selected)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_tab_in_panel(
                        select_panel.clone(),
                        position,
                        select_tab.clone(),
                        cx,
                    );
                    match select_tab.clone() {
                        PanelTab::Tool { view, .. } => {
                            if let Some(resource) = select_tab.resource() {
                                cx.emit(UiCommand::ActivateViewResource {
                                    view,
                                    resource: resource.to_owned(),
                                });
                            }
                        }
                        PanelTab::Document(document_id) => {
                            cx.emit(UiCommand::ActivateDocument(document_id));
                        }
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        if this.tab_mutations_blocked {
                            return;
                        }
                        this.tab_context =
                            Some((context_panel.clone(), context_tab.clone(), event.position));
                        client_ui_kit::gpui_compat::focus(window, &this.focus_handle, cx);
                        cx.notify();
                    }),
                );
                cell.tooltip(move |_, cx| {
                    cx.new(|_| super::panel_tabs::TabLabelTooltip {
                        label: tooltip_label.clone(),
                    })
                    .into()
                })
                .into_any_element()
            })
            .collect();
        items.push(super::panel_tabs::add_tool_button(panel_id, "rail", cx).into_any_element());

        // 列優先で並べる。行数は 1 列目に入る数。
        let rows = items.len().div_ceil(columns);
        let mut grid_columns: Vec<Vec<gpui::AnyElement>> =
            (0..columns).map(|_| Vec::new()).collect();
        for (index, item) in items.into_iter().enumerate() {
            grid_columns[(index / rows).min(columns - 1)].push(item);
        }
        let mut grid = div().flex().flex_row().items_start().gap(px(RAIL_GAP));
        for column in grid_columns {
            grid = grid.child(
                div()
                    .w(tokens::size::HEADER_BUTTON)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(RAIL_GAP))
                    .children(column),
            );
        }

        div()
            .id(ElementId::Name(
                format!("sidebar-rail-{:?}", position).into(),
            ))
            .debug_selector({
                let id = format!("sidebar-rail-{:?}", position);
                move || id.clone()
            })
            .flex_shrink_0()
            .h_full()
            .pt(px(3.0))
            // 内側（パネル側）だけ、ヘッダーと同じ余白を空ける。
            .when(position == ZonePosition::Left, |rail| {
                rail.pr(px(rail_inner_padding()))
            })
            .when(position == ZonePosition::Right, |rail| {
                rail.pl(px(rail_inner_padding()))
            })
            .child(grid)
            .on_mouse_down(MouseButton::Right, chrome_menu_handler(surface, cx))
    }
}
