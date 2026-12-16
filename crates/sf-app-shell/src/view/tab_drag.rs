//! タブのドラッグ中の状態。GPUI の Entity でウィンドウ群を区別する。

use crate::PanelTab;

#[derive(Clone, Debug)]
pub struct DraggedPanelTab {
    pub group: Option<gpui::EntityId>,
    pub source_host: crate::model::window_group::HostId,
    pub source_panel: crate::PanelId,
    pub tab: PanelTab,
}

impl DraggedPanelTab {
    /// Returns true only when both group IDs are present and equal.
    pub fn belongs_to(&self, group: Option<gpui::EntityId>) -> bool {
        self.group.is_some() && self.group == group
    }
}

/// ドラッグ開始だけでは配置を変えない。取消後の MouseUp も移動に使わない。
#[derive(Default)]
pub(crate) struct TabDragState(Option<DraggedPanelTab>);

impl TabDragState {
    /// Records a drag, replacing any pending one without changing tab placement.
    pub fn begin(&mut self, drag: DraggedPanelTab) {
        self.0 = Some(drag);
    }

    /// Clears the pending drag and reports whether one existed.
    pub fn cancel(&mut self) -> bool {
        self.0.take().is_some()
    }

    pub fn current(&self) -> Option<&DraggedPanelTab> {
        self.0.as_ref()
    }

    /// Consumes the pending drag, returning it only if GPUI still considers the release active.
    pub fn release(&mut self, active: bool) -> Option<DraggedPanelTab> {
        self.0.take().filter(|_| active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_rejects_another_group_even_when_host_and_tab_ids_match() {
        let drag = DraggedPanelTab {
            group: Some(1.into()),
            source_host: 1,
            source_panel: crate::PanelId::new(1),
            tab: PanelTab::tool("terminal"),
        };
        assert!(drag.belongs_to(Some(1.into())));
        assert!(!drag.belongs_to(Some(2.into())));
        assert!(!drag.belongs_to(None));
    }

    #[test]
    fn cancelled_or_expired_drag_cannot_move_on_late_mouse_up() {
        let mut state = TabDragState::default();
        let drag = DraggedPanelTab {
            group: Some(1.into()),
            source_host: 0,
            source_panel: crate::PanelId::new(1),
            tab: PanelTab::tool("terminal"),
        };
        state.begin(drag.clone());
        state.cancel();
        assert!(state.release(true).is_none());
        state.begin(drag.clone());
        assert!(state.release(false).is_none());
        assert!(state.release(true).is_none());
        state.begin(drag);
        assert!(state.release(true).is_some());
        assert!(state.release(true).is_none());
    }
}
