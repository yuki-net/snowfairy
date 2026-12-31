//! Zoneの表示状態とPanelを管理する。

use crate::model::panel_layout::{Axis, PanelLayout};
use crate::{PanelHost, PanelId, PanelTab};
mod geometry;
use sf_protocol::extension_ui::ZonePosition;

type VisualBoundary = (PanelId, PanelId, Axis, (f32, f32, f32, f32), f32);

/// ZoneはPanelの並びと表示状態を所有する。空Panelの閉鎖中だけ一時的に残す。
#[derive(Clone, Debug)]
pub(crate) struct Zone {
    pub(crate) position: ZonePosition,
    pub(crate) layout: Option<PanelLayout>,
    pub(crate) panels: std::collections::BTreeMap<PanelId, PanelHost>,
    pub(crate) open: bool,
    pub(crate) extent_ratio: f32,
    closing: std::collections::BTreeMap<PanelId, sf_ui_kit::time::Instant>,
    hiding: std::collections::BTreeMap<PanelId, sf_ui_kit::time::Instant>,
    transition: Option<(sf_ui_kit::time::Instant, f32, f32)>,
}

impl Zone {
    pub(crate) fn new(position: ZonePosition) -> Self {
        Self {
            position,
            layout: None,
            panels: Default::default(),
            open: position == ZonePosition::Main,
            extent_ratio: crate::model::zone_policy::ZonePolicy::for_position(position)
                .default_extent_ratio(),
            closing: Default::default(),
            hiding: Default::default(),
            transition: None,
        }
    }

    /// Zoneの表示切替は各Panelの個別表示状態を変更しない。
    pub(crate) fn set_open(&mut self, open: bool) {
        let policy = crate::model::zone_policy::ZonePolicy::for_position(self.position);
        let open = open || !policy.user_closable;
        if self.open != open {
            let now = sf_ui_kit::time::Instant::now();
            let from = self.visual_factor(now);
            self.open = open;
            self.transition = Some((now, from, if open { 1.0 } else { 0.0 }));
        }
    }

    pub(crate) fn finish_transition_immediately(&mut self) {
        self.transition = None;
    }

    pub(crate) fn visual_factor(&self, now: sf_ui_kit::time::Instant) -> f32 {
        self.transition
            .map_or(if self.open { 1.0 } else { 0.0 }, |(started, from, to)| {
                let elapsed = now.saturating_duration_since(started).as_secs_f32();
                let progress = (elapsed
                    / crate::model::panel_transition::PANEL_ANIMATION_DURATION.as_secs_f32())
                .clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - progress).powi(3);
                from + (to - from) * eased
            })
    }

    pub(crate) fn animating(&self, now: sf_ui_kit::time::Instant) -> bool {
        self.transition.is_some_and(|(start, _, _)| {
            now.saturating_duration_since(start)
                < crate::model::panel_transition::PANEL_ANIMATION_DURATION
        }) || !self.closing.is_empty()
            || !self.hiding.is_empty()
    }

    pub(crate) fn hiding_since(&self, id: &PanelId) -> Option<sf_ui_kit::time::Instant> {
        self.hiding.get(id).copied()
    }

    pub(crate) fn panel_visual_factor(&self, id: &PanelId, now: sf_ui_kit::time::Instant) -> f32 {
        self.closing_since(id)
            .or_else(|| self.hiding_since(id))
            .map_or(1.0, |started| {
                let duration =
                    crate::model::panel_transition::PANEL_ANIMATION_DURATION.as_secs_f32();
                (1.0 - now.saturating_duration_since(started).as_secs_f32() / duration)
                    .clamp(0.0, 1.0)
            })
    }

    pub(crate) fn set_panel_open(&mut self, id: &PanelId, open: bool) -> bool {
        if !open
            && crate::model::zone_policy::ZonePolicy::for_position(self.position).keep_empty_panel
        {
            return false;
        }
        let Some(panel) = self.panels.get_mut(id) else {
            return false;
        };
        let was_open = panel.open;
        panel.set_open_immediate(open);
        if open {
            self.closing.remove(id);
            self.hiding.remove(id);
        } else if was_open {
            self.hiding
                .entry(id.clone())
                .or_insert_with(sf_ui_kit::time::Instant::now);
        }
        if open {
            self.set_open(true);
        } else if self.position != ZonePosition::Main
            && self.panels.values().all(|panel| !panel.open)
        {
            self.set_open(false);
        }
        true
    }

    /// 初回のPanelはZoneに作成し、既存Panelの端への追加は同じZone内に限定する。
    pub(crate) fn add_panel(
        &mut self,
        id: PanelId,
        tabs: Vec<PanelTab>,
        at: Option<(&PanelId, Axis, bool)>,
    ) -> bool {
        let policy = crate::model::zone_policy::ZonePolicy::for_position(self.position);
        if (tabs.is_empty() && !policy.keep_empty_panel)
            || self.panels.contains_key(&id)
            || policy
                .max_panels
                .is_some_and(|max| self.panels.len() >= max)
        {
            return false;
        }
        if let Some((target, axis, before)) = at {
            if !policy.can_add(self.panels.len()) || policy.growth() != Some((axis, before)) {
                return false;
            }
            let mut ids = Vec::new();
            if let Some(layout) = &self.layout {
                layout.panels(&mut ids);
            }
            let end = if before { ids.first() } else { ids.last() };
            if end != Some(target) {
                return false;
            }
        }
        match (&mut self.layout, at) {
            (None, None) => self.layout = Some(PanelLayout::Panel(id.clone())),
            (Some(layout), Some((target, axis, before))) => {
                if !layout.insert_at_edge(target, id.clone(), axis, before) {
                    return false;
                }
            }
            _ => return false,
        }
        self.panels.insert(id, PanelHost::new(tabs, true));
        self.set_open(true);
        true
    }

    /// 最後のTabの移動後は閉鎖中として保持し、描画側が遷移終了後に除去する。
    pub(crate) fn begin_empty_close(
        &mut self,
        id: &PanelId,
        now: sf_ui_kit::time::Instant,
    ) -> bool {
        if crate::model::zone_policy::ZonePolicy::for_position(self.position).keep_empty_panel {
            return false;
        }
        if !self
            .panels
            .get(id)
            .is_some_and(|panel| panel.tabs.is_empty())
        {
            return false;
        }
        self.closing.entry(id.clone()).or_insert(now);
        if self.position != ZonePosition::Main
            && self.panels.iter().all(|(panel_id, panel)| {
                panel_id == id || !panel.open || self.closing.contains_key(panel_id)
            })
        {
            self.set_open(false);
        }
        true
    }

    pub(crate) fn closing_since(&self, id: &PanelId) -> Option<sf_ui_kit::time::Instant> {
        self.closing.get(id).copied()
    }

    pub(crate) fn cancel_empty_close(&mut self, id: &PanelId) {
        self.closing.remove(id);
    }

    pub(crate) fn closing_ids(&self) -> Vec<PanelId> {
        self.closing.keys().cloned().collect()
    }

    pub(crate) fn finish_animations(&mut self, now: sf_ui_kit::time::Instant) {
        let duration = crate::model::panel_transition::PANEL_ANIMATION_DURATION;
        self.hiding
            .retain(|_, started| now.saturating_duration_since(*started) < duration);
        if self
            .transition
            .is_some_and(|(started, _, _)| now.saturating_duration_since(started) >= duration)
        {
            self.transition = None;
        }
    }

    /// 閉鎖中にTabが再追加された場合はそのPanelを保持する。
    /// 空の Panel をユーザー操作で Zone から取り除く。タブを持つ Panel は対象外。
    pub(crate) fn remove_empty_panel(&mut self, id: &PanelId) -> bool {
        if !self
            .panels
            .get(id)
            .is_some_and(|panel| panel.tabs.is_empty())
        {
            return false;
        }
        let removed = match self.layout.as_mut() {
            Some(PanelLayout::Panel(current)) if current == id => {
                self.layout = None;
                true
            }
            Some(layout) => layout.remove(id),
            None => false,
        };
        if !removed {
            return false;
        }
        self.panels.remove(id);
        self.closing.remove(id);
        self.hiding.remove(id);
        if self.position != ZonePosition::Main && self.panels.values().all(|panel| !panel.open) {
            self.set_open(false);
        }
        true
    }

    pub(crate) fn finish_empty_close(&mut self, id: &PanelId) -> bool {
        if crate::model::zone_policy::ZonePolicy::for_position(self.position).keep_empty_panel {
            return false;
        }
        if !self.closing.contains_key(id) {
            return false;
        }
        if !self
            .panels
            .get(id)
            .is_some_and(|panel| panel.tabs.is_empty())
        {
            self.closing.remove(id);
            return false;
        }
        if matches!(&self.layout, Some(PanelLayout::Panel(current)) if current == id) {
            self.layout = None;
        } else if !self.layout.as_mut().is_some_and(|layout| layout.remove(id)) {
            return false;
        }
        self.closing.remove(id);
        self.hiding.remove(id);
        self.panels.remove(id);
        if self.panels.values().all(|panel| !panel.open) && self.position != ZonePosition::Main {
            self.set_open(false);
        }
        true
    }
}
mod serialize;
