use super::*;
use crate::view::main::customize::DraggedChromeItem;
use sf_protocol::extension_ui::{ChromeRegion, ChromeSurface, ZonePosition};

const RAIL_CELL: f32 = 28.0;
const RAIL_GAP: f32 = 4.0;
const RAIL_PAD: f32 = 6.0;

impl Shell {
    fn rail_width(columns: u8) -> f32 {
        let columns = f32::from(columns);
        columns * RAIL_CELL + (columns - 1.0).max(0.0) * RAIL_GAP + RAIL_PAD * 2.0
    }

    fn render_toolbar_rail(
        &self,
        side: ChromeSurface,
        columns: u8,
        frame_width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let width = Self::rail_width(columns);
        let content_width = width - RAIL_PAD * 2.0;
        let surface = side;
        let debug_side = match side {
            ChromeSurface::LeftBar => "left",
            _ => "right",
        };
        let mut rail = div()
            .debug_selector(move || format!("toolbar-rail-{debug_side}"))
            .absolute()
            .top_0()
            .h_full()
            .w(px(width))
            .when(surface == ChromeSurface::LeftBar, |rail| rail.left_0())
            .when(surface == ChromeSurface::RightBar, |rail| {
                rail.left(px(frame_width - width))
            })
            .bg(colors.surface_canvas)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(12.0))
            .px(px(RAIL_PAD))
            .py(px(RAIL_PAD));
        for region in [ChromeRegion::Start, ChromeRegion::End] {
            let visible = self
                .shell
                .chrome
                .slots(surface, region)
                .into_iter()
                .filter(|slot| {
                    slot.visibility
                        != sf_protocol::extension_ui::ChromeItemVisibility::PanelControls
                        || self.shell.show_panel_controls
                })
                .collect::<Vec<_>>();
            let mut group = div()
                .id(ElementId::Name(
                    format!("rail-group-{}-{region:?}", surface.id()).into(),
                ))
                .flex()
                .flex_wrap()
                .gap(px(RAIL_GAP))
                .w(px(content_width))
                .on_drop(
                    cx.listener(move |this, dragged: &DraggedChromeItem, _, cx| {
                        this.drop_chrome_item(dragged, surface, region, None, cx);
                    }),
                );
            if visible.is_empty() && self.customize_open {
                for _ in 0..columns {
                    group = group.child(
                        div()
                            .w(px(RAIL_CELL))
                            .h(px(RAIL_CELL))
                            .rounded(tokens::radius::CONTROL)
                            .border_1()
                            .border_color(colors.border_default)
                            .opacity(0.6),
                    );
                }
            }
            for slot in &visible {
                let content = self.render_chrome_slot(slot, cx);
                let wrapped = self.chrome_slot_wrapper(content, slot, cx);
                group = group.child(
                    div()
                        .w(px(RAIL_CELL))
                        .h(px(RAIL_CELL))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(wrapped),
                );
            }
            rail = rail.child(group);
        }
        rail
    }

    /// フレーム内の左右ツールバーレールと、閉じたゾーンの外側ハンドルを描く。
    pub(super) fn render_frame_chrome(
        &self,
        geometry: &crate::model::dock_geometry::DockGeometry,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let left_columns = self.shell.chrome.left_toolbar_columns();
        let right_columns = self.shell.chrome.right_toolbar_columns();
        let frame_width = geometry.frame.width;
        let mut layer = div().absolute().left_0().top_0().size_full();
        let mut any = false;
        if left_columns > 0 {
            any = true;
            layer = layer.child(self.render_toolbar_rail(
                ChromeSurface::LeftBar,
                left_columns,
                frame_width,
                cx,
            ));
        }
        if right_columns > 0 {
            any = true;
            layer = layer.child(self.render_toolbar_rail(
                ChromeSurface::RightBar,
                right_columns,
                frame_width,
                cx,
            ));
        }
        for position in [
            ZonePosition::Left,
            ZonePosition::Right,
            ZonePosition::Bottom,
        ] {
            if !self.shell.layout.zone_open(position) {
                any = true;
                layer = layer.child(self.zone_reveal_handle(position, cx));
            }
        }
        any.then_some(layer)
    }

    fn zone_reveal_handle(
        &self,
        position: ZonePosition,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let horizontal = position == ZonePosition::Bottom;
        let id = match position {
            ZonePosition::Left => "zone-reveal-left",
            ZonePosition::Right => "zone-reveal-right",
            ZonePosition::Bottom => "zone-reveal-bottom",
            ZonePosition::Main => "zone-reveal-main",
        };
        let mut handle = div()
            .id(id)
            .debug_selector(move || id.into())
            .absolute()
            .group(id)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_zone(position, cx)));
        let line = if horizontal {
            handle = handle
                .left_0()
                .bottom_0()
                .w_full()
                .h(px(5.0))
                .cursor(CursorStyle::ResizeUpDown);
            div()
                .absolute()
                .bottom(px(2.0))
                .left_0()
                .right_0()
                .h(px(1.0))
        } else if position == ZonePosition::Left {
            handle = handle
                .left_0()
                .top_0()
                .w(px(5.0))
                .h_full()
                .cursor(CursorStyle::ResizeLeftRight);
            div().absolute().top_0().bottom_0().w(px(1.0)).left(px(2.0))
        } else {
            handle = handle
                .right_0()
                .top_0()
                .w(px(5.0))
                .h_full()
                .cursor(CursorStyle::ResizeLeftRight);
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(1.0))
                .right(px(2.0))
        };
        handle.child(
            line.opacity(0.0)
                .group_hover(id, |style| style.opacity(0.3))
                .bg(colors.accent_base),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_width_matches_column_metrics() {
        assert_eq!(Shell::rail_width(1), 40.0);
        assert_eq!(Shell::rail_width(2), 72.0);
    }
}
