use super::*;
mod rails;
use crate::model::panel_layout::Axis;

impl Shell {
    /// 全Zoneを同じPanel配置Rendererで描画する。
    pub fn render_main(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let now = sf_ui_kit::time::Instant::now();
        if self.shell.layout.has_closing_panels() || self.shell.bottom_span_is_animating(now) {
            window.request_animation_frame();
        }
        let viewport = window.viewport_size();
        self.shell
            .layout_profile
            .set(sf_ui_kit::layout_profile::LayoutProfile::resolve(
                Some(self.shell.layout_profile.get()),
                f32::from(viewport.width),
            ));
        let geometry = crate::model::dock_geometry::DockGeometry::calculate_with_chrome(
            &self.shell.layout,
            (f32::from(viewport.width), f32::from(viewport.height)),
            self.detached,
            (
                self.shell.bottom_spans_left_layout(now),
                self.shell.bottom_spans_right_layout(now),
            ),
            self.shell
                .chrome
                .metrics(now, &self.shell.layout, self.customize_open),
            now,
        );
        let mut frame = div()
            .debug_selector(|| "dock-frame".into())
            .relative()
            .mt(px(geometry.frame_margin))
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .overflow_hidden();
        for (&position, rect) in &geometry.zones {
            frame = frame.child(
                self.render_zone(position, &geometry, now, cx)
                    .absolute()
                    .left(px(rect.x - geometry.frame.x))
                    .top(px(rect.y - geometry.frame.y))
                    .w(px(rect.width))
                    .h(px(rect.height)),
            );
            self.zone_bounds.borrow_mut().insert(
                position,
                gpui::Bounds::new(
                    point(px(rect.x), px(rect.y)),
                    gpui::size(px(rect.width), px(rect.height)),
                ),
            );
        }
        for (id, rect) in &geometry.panels {
            let bounds = gpui::Bounds::new(
                point(px(rect.x), px(rect.y)),
                gpui::size(px(rect.width), px(rect.height)),
            );
            self.panel_bounds.borrow_mut().insert(id.clone(), bounds);
            if let Some(position) = self.shell.layout.zone_for_panel(id) {
                self.zone_panel_bounds
                    .borrow_mut()
                    .entry(position)
                    .or_insert(bounds);
            }
        }
        let gap = geometry.gap;
        if let Some(left) = geometry.zones.get(&ZonePosition::Left) {
            frame = frame.child(
                self.render_resize_handle(ResizeTarget::Left, false, cx)
                    .absolute()
                    .left(px(left.x + left.width))
                    .top(px(left.y - geometry.frame.y))
                    .w(px(gap))
                    .h(px(left.height)),
            );
        }
        if let Some(right) = geometry.zones.get(&ZonePosition::Right) {
            frame = frame.child(
                self.render_resize_handle(ResizeTarget::Right, false, cx)
                    .absolute()
                    .left(px((right.x - gap).max(0.0)))
                    .top(px(right.y - geometry.frame.y))
                    .w(px(gap))
                    .h(px(right.height)),
            );
        }
        if let Some(bottom) = geometry.zones.get(&ZonePosition::Bottom) {
            frame = frame.child(
                self.render_resize_handle(ResizeTarget::Bottom, true, cx)
                    .absolute()
                    .left(px(bottom.x))
                    .top(px((bottom.y - geometry.frame.y - gap).max(0.0)))
                    .w(px(bottom.width))
                    .h(px(gap)),
            );
        }
        if let Some(rails) = self.render_frame_chrome(&geometry, cx) {
            frame = frame.child(rails);
        }
        *self.dock_geometry.borrow_mut() = Some(geometry);
        frame
    }

    fn render_zone(
        &self,
        position: ZonePosition,
        geometry: &crate::model::dock_geometry::DockGeometry,
        now: sf_ui_kit::time::Instant,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let zone = self.shell.layout.zone(position);
        let zone_rect = geometry.zones[&position];
        let mut root = div()
            .relative()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .overflow_hidden();
        for (id, rect) in &geometry.panels {
            if let Some(panel) = self
                .shell
                .layout
                .panel(id)
                .filter(|_| self.shell.layout.zone_for_panel(id) == Some(position))
            {
                root = root.child(
                    self.render_panel_window(position, panel, id, cx)
                        .absolute()
                        .left(px(rect.x - zone_rect.x))
                        .top(px(rect.y - zone_rect.y))
                        .w(px(rect.width))
                        .h(px(rect.height))
                        .opacity(zone.panel_visual_factor(id, now)),
                );
            }
        }
        for boundary in geometry
            .panel_boundaries
            .iter()
            .filter(|boundary| boundary.zone == position)
        {
            let rect = boundary.rect;
            root = root.child(
                self.render_panel_boundary(boundary.clone(), cx)
                    .absolute()
                    .left(px(rect.x - zone_rect.x))
                    .top(px(rect.y - zone_rect.y))
                    .w(px(rect.width))
                    .h(px(rect.height)),
            );
        }
        if geometry.panels.keys().all(|id| {
            self.shell
                .layout
                .zone_for_panel(id)
                .is_none_or(|zone| zone != position)
        }) {
            root = root.child(
                sf_ui_kit::components::panel_surface(cx)
                    .id(ElementId::Name(format!("empty-zone-{position:?}").into()))
                    .size_full()
                    .child(self.render_empty_zone(position, cx)),
            );
        }
        if let Some(preview) = self
            .drop_target
            .as_ref()
            .filter(|preview| preview.zone == position && preview.rect.is_some())
        {
            let (x, y, width, height) = preview.rect.unwrap();
            root = root.child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(width))
                    .h(px(height))
                    .bg(theme::colors(cx).selection_row)
                    .opacity(0.55),
            );
        } else if self.drop_target.as_ref().is_some_and(
            |preview| matches!(preview.target, PanelDrop::IntoZone(target) if target == position),
        ) {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(theme::colors(cx).selection_row)
                    .opacity(0.55),
            );
        }
        root
    }

    fn render_panel_boundary(
        &self,
        boundary: crate::model::dock_geometry::PanelBoundary,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let axis = boundary.axis;
        let colors = theme::colors(cx);
        let group = format!(
            "panel-boundary-{:?}-{}-{}",
            boundary.zone,
            boundary.first.as_str(),
            boundary.second.as_str()
        );
        let line = match axis {
            Axis::Horizontal => div().w(px(2.0)).h_full(),
            Axis::Vertical => div().w_full().h(px(2.0)),
        }
        .bg(colors.accent_base)
        .opacity(0.0)
        .group_hover(group.clone(), |style| style.opacity(0.3));
        let handle = div()
            .id(ElementId::Name(group.clone().into()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .group(group)
            .min_w(px(0.0))
            .min_h(px(0.0))
            .child(line)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.start_panel_resize(
                        boundary.clone(),
                        event.position,
                        window.viewport_size(),
                        cx,
                    );
                }),
            );
        match axis {
            Axis::Horizontal => handle.cursor(CursorStyle::ResizeLeftRight),
            Axis::Vertical => handle.cursor(CursorStyle::ResizeUpDown),
        }
    }
}

#[cfg(test)]
mod tests;
