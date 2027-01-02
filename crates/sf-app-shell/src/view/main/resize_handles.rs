use std::collections::HashSet;

use gpui::App;
use sf_ui_kit::components::{ResizeAxis, ResizeHandle, ResizeHandleOptions, ResizeStart};

use super::Shell;
use crate::ResizeTarget;
use crate::model::dock_geometry::{DockGeometry, PanelBoundary};
use crate::model::panel_layout::Axis;

pub(super) fn zone_axis(target: ResizeTarget) -> ResizeAxis {
    match target {
        ResizeTarget::Left | ResizeTarget::Right => ResizeAxis::Horizontal,
        ResizeTarget::Bottom => ResizeAxis::Vertical,
    }
}

pub(super) fn panel_axis(axis: Axis) -> ResizeAxis {
    match axis {
        Axis::Horizontal => ResizeAxis::Horizontal,
        Axis::Vertical => ResizeAxis::Vertical,
    }
}

pub(super) fn zone_selector(target: ResizeTarget) -> &'static str {
    match target {
        ResizeTarget::Left => "shell-resize-handle-left",
        ResizeTarget::Right => "shell-resize-handle-right",
        ResizeTarget::Bottom => "shell-resize-handle-bottom",
    }
}

pub(super) fn panel_selector(boundary: &PanelBoundary) -> String {
    format!(
        "shell-panel-resize-{:?}-{}-{}-{:?}",
        boundary.zone,
        boundary.first.as_str(),
        boundary.second.as_str(),
        boundary.axis
    )
    .to_lowercase()
}

impl Shell {
    pub(super) fn resize_handle_component(
        &self,
        selector: &str,
        axis: ResizeAxis,
        options: ResizeHandleOptions,
        on_start: ResizeStart,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let existing = self.resize_handles.borrow().get(selector).cloned();
        let handle = match existing {
            Some(handle) => handle,
            None => {
                let handle = ResizeHandle::new(axis, selector.to_owned());
                self.resize_handles
                    .borrow_mut()
                    .insert(selector.to_owned(), handle.clone());
                handle
            }
        };
        handle.render(options, on_start, cx)
    }

    pub(super) fn prune_resize_handles(&self, geometry: &DockGeometry) {
        let mut active = HashSet::new();
        for target in [
            ResizeTarget::Left,
            ResizeTarget::Right,
            ResizeTarget::Bottom,
        ] {
            active.insert(zone_selector(target).to_owned());
        }
        for boundary in &geometry.panel_boundaries {
            active.insert(panel_selector(boundary));
        }
        self.resize_handles
            .borrow_mut()
            .retain(|key, _| active.contains(key));
    }
}
