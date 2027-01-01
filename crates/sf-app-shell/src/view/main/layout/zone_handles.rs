use super::*;
use crate::model::dock_geometry::{DockGeometry, DockRect};
use crate::state::chrome::RAIL_PAD;
use crate::view::main::resize_handles::{zone_axis, zone_selector};
use sf_protocol::extension_ui::ChromeSurface;
use sf_ui_kit::components::{
    RESIZE_HANDLE_HITBOX, ResizeAxis, ResizeHandleOptions, ResizeHandleRect, ResizeStart,
    centered_handle_rect,
};
use sf_ui_kit::time::Instant;

const BOTTOM_REVEAL_OFFSET: f32 = 2.0;
const BOTTOM_REVEAL_MIN_FOOTER: f32 = RESIZE_HANDLE_HITBOX + BOTTOM_REVEAL_OFFSET;

fn lerp_slot(from: ResizeHandleRect, to: ResizeHandleRect, t: f32) -> ResizeHandleRect {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    ResizeHandleRect {
        left: mix(from.left, to.left),
        top: mix(from.top, to.top),
        width: mix(from.width, to.width),
        height: mix(from.height, to.height),
    }
}

fn reveal_rect(position: ZonePosition, geometry: &DockGeometry) -> ResizeHandleRect {
    let frame = geometry.frame;
    let gap = geometry.gap;
    let main = geometry.zones.get(&ZonePosition::Main);
    let hitbox = RESIZE_HANDLE_HITBOX;
    match position {
        ZonePosition::Left => {
            let main_left = main.map_or(0.0, |rect| rect.x - frame.x);
            ResizeHandleRect {
                left: if main_left > 0.0 {
                    main_left - gap + (gap - hitbox) / 2.0
                } else {
                    0.0
                },
                top: 0.0,
                width: hitbox,
                height: frame.height,
            }
        }
        ZonePosition::Right => {
            let main_right = main.map_or(frame.width, |rect| rect.x + rect.width - frame.x);
            ResizeHandleRect {
                left: if main_right < frame.width {
                    main_right + (gap - hitbox) / 2.0
                } else {
                    frame.width - hitbox
                },
                top: 0.0,
                width: hitbox,
                height: frame.height,
            }
        }
        ZonePosition::Bottom => {
            let main_left = main.map_or(0.0, |rect| rect.x - frame.x);
            let main_width = main.map_or(frame.width, |rect| rect.width);
            let main_bottom = main.map_or(frame.height, |rect| rect.y + rect.height - frame.y);
            let lane_top = (main_bottom.min(frame.height) - gap).max(0.0);
            let fallback_top = lane_top + (gap - hitbox) / 2.0;
            let footer_top = frame.height + BOTTOM_REVEAL_OFFSET;
            let footer_progress = (geometry.bottom_band / BOTTOM_REVEAL_MIN_FOOTER).clamp(0.0, 1.0);
            let top = fallback_top + (footer_top - fallback_top) * footer_progress;
            let max_top = (frame.height + geometry.bottom_band - hitbox).max(0.0);
            ResizeHandleRect {
                left: main_left,
                top: top.clamp(0.0, max_top),
                width: main_width,
                height: hitbox,
            }
        }
        ZonePosition::Main => ResizeHandleRect {
            left: 0.0,
            top: 0.0,
            width: hitbox,
            height: frame.height,
        },
    }
}

fn boundary_rect(
    position: ZonePosition,
    geometry: &DockGeometry,
    axis: ResizeAxis,
) -> Option<ResizeHandleRect> {
    let zone = geometry.zones.get(&position)?;
    let frame = geometry.frame;
    let gap = geometry.gap;
    let rect = match position {
        ZonePosition::Left => DockRect {
            x: zone.x + zone.width - frame.x,
            y: zone.y - frame.y,
            width: gap,
            height: zone.height,
        },
        ZonePosition::Right => DockRect {
            x: (zone.x - gap - frame.x).max(0.0),
            y: zone.y - frame.y,
            width: gap,
            height: zone.height,
        },
        ZonePosition::Bottom => DockRect {
            x: zone.x - frame.x,
            y: (zone.y - frame.y - gap).max(0.0),
            width: zone.width,
            height: gap,
        },
        ZonePosition::Main => return None,
    };
    Some(centered_handle_rect(
        axis,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
    ))
}

impl Shell {
    pub(crate) fn render_zone_handles(
        &self,
        geometry: &DockGeometry,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let frame = geometry.frame;
        let left_rail = if self.shell.chrome.left_toolbar_columns() > 0 {
            self.shell
                .chrome
                .rail_width_for(ChromeSurface::LeftBar, self.customize_open)
        } else {
            0.0
        };
        let right_rail = if self.shell.chrome.right_toolbar_columns() > 0 {
            self.shell
                .chrome
                .rail_width_for(ChromeSurface::RightBar, self.customize_open)
        } else {
            0.0
        };
        let mut layer = div().absolute().left_0().top_0().size_full();
        for (position, target) in [
            (ZonePosition::Left, ResizeTarget::Left),
            (ZonePosition::Right, ResizeTarget::Right),
            (ZonePosition::Bottom, ResizeTarget::Bottom),
        ] {
            let axis = zone_axis(target);
            let mut reveal = reveal_rect(position, geometry);
            if position == ZonePosition::Left && left_rail > 0.0 {
                reveal.left = (RAIL_PAD - RESIZE_HANDLE_HITBOX) / 2.0;
            } else if position == ZonePosition::Right && right_rail > 0.0 {
                reveal.left = frame.width - RAIL_PAD + (RAIL_PAD - RESIZE_HANDLE_HITBOX) / 2.0;
            }
            let boundary = boundary_rect(position, geometry, axis);
            let factor = self.shell.layout.zone(position).visual_factor(now);
            let slot = boundary.map_or(reveal, |boundary| lerp_slot(reveal, boundary, factor));
            let reveal_mode = !self.shell.layout.zone_open(position);
            let active = self.shell.resizing == Some(target);
            let shell = cx.entity().downgrade();
            let on_start: ResizeStart = Rc::new(move |position, window, cx| {
                let _ = shell.update(cx, |this, cx| {
                    this.start_resize(target, position, window.viewport_size(), reveal_mode, cx);
                });
            });
            let handle = self.resize_handle_component(
                zone_selector(target),
                axis,
                ResizeHandleOptions::default().active(active),
                on_start,
                cx,
            );
            let max_left = (frame.width - slot.width).max(0.0);
            let max_top = (frame.height + geometry.bottom_band - slot.height).max(0.0);
            let left = frame.x + slot.left.clamp(0.0, max_left);
            let top = frame.y + slot.top.clamp(0.0, max_top);
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(slot.width))
                    .h(px(slot.height))
                    .child(handle),
            );
        }
        layer
    }
}
