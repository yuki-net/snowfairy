use super::*;
use crate::model::panel_layout::PanelLayout;

impl DockLayout {
    fn panel_overlap_limits(position: ZonePosition) -> (usize, usize) {
        match position {
            ZonePosition::Main => (4, 4),
            _ => (3, 2),
        }
    }

    fn layout_overlap(&self, layout: &PanelLayout, candidate: &PanelId) -> (usize, usize) {
        let mut rects = Vec::new();
        fn walk(
            node: &PanelLayout,
            x0: f32,
            x1: f32,
            y0: f32,
            y1: f32,
            panels: &mut dyn FnMut(&PanelId) -> bool,
            rects: &mut Vec<(f32, f32, f32, f32)>,
        ) {
            match node {
                PanelLayout::Panel(id) => {
                    if panels(id) {
                        rects.push((x0, x1, y0, y1));
                    }
                }
                PanelLayout::Arrangement {
                    axis,
                    children,
                    weights,
                } => {
                    let sum: f32 = weights
                        .iter()
                        .copied()
                        .filter(|weight| weight.is_finite() && *weight > 0.0)
                        .sum();
                    let sum = if sum > 0.0 { sum } else { 1.0 };
                    let mut offset = 0.0;
                    for (index, child) in children.iter().enumerate() {
                        let weight = weights
                            .get(index)
                            .copied()
                            .filter(|weight| weight.is_finite() && *weight > 0.0)
                            .unwrap_or(1.0);
                        let fraction = weight / sum;
                        match axis {
                            Axis::Horizontal => {
                                let next = offset + fraction;
                                walk(
                                    child,
                                    x0 + (x1 - x0) * offset,
                                    x0 + (x1 - x0) * next,
                                    y0,
                                    y1,
                                    panels,
                                    rects,
                                );
                                offset = next;
                            }
                            Axis::Vertical => {
                                let next = offset + fraction;
                                walk(
                                    child,
                                    x0,
                                    x1,
                                    y0 + (y1 - y0) * offset,
                                    y0 + (y1 - y0) * next,
                                    panels,
                                    rects,
                                );
                                offset = next;
                            }
                        }
                    }
                }
            }
        }
        let mut visible =
            |id: &PanelId| id == candidate || self.panel(id).is_some_and(|panel| panel.open);
        walk(layout, 0.0, 1.0, 0.0, 1.0, &mut visible, &mut rects);
        let overlap = |mut intervals: Vec<(f32, f32)>| {
            let mut events = Vec::new();
            for (start, end) in intervals.drain(..) {
                if end - start <= 1e-7 {
                    continue;
                }
                events.push((start, 1isize));
                events.push((end, -1isize));
            }
            events.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.1.cmp(&b.1))
            });
            let mut active = 0isize;
            let mut best = 0isize;
            for (_, delta) in events {
                active += delta;
                best = best.max(active);
            }
            best.max(0) as usize
        };
        let columns = overlap(rects.iter().map(|rect| (rect.0, rect.1)).collect());
        let rows = overlap(rects.iter().map(|rect| (rect.2, rect.3)).collect());
        (columns, rows)
    }

    fn can_add_empty_panel_at(&self, panel_id: &PanelId, axis: Axis, before: bool) -> bool {
        let Some(position) = self.zone_for_panel(panel_id) else {
            return false;
        };
        let Some(layout) = self.zone(position).layout.as_ref() else {
            return false;
        };
        let candidate = PanelId::new(u64::MAX);
        let mut simulated = layout.clone();
        if !simulated.insert_at_edge(panel_id, candidate.clone(), axis, before) {
            return false;
        }
        let (columns, rows) = self.layout_overlap(&simulated, &candidate);
        let (max_columns, max_rows) = Self::panel_overlap_limits(position);
        columns <= max_columns && rows <= max_rows
    }

    fn add_empty_panel_at(
        &mut self,
        panel_id: &PanelId,
        axis: Axis,
        before: bool,
    ) -> Option<PanelId> {
        if !self.can_add_empty_panel_at(panel_id, axis, before) {
            return None;
        }
        let position = self.zone_for_panel(panel_id)?;
        let id = self.allocate_id();
        let zone = self.zones.get_mut(&position)?;
        let layout = zone.layout.as_mut()?;
        if !layout.insert_at_edge(panel_id, id.clone(), axis, before) {
            return None;
        }
        zone.panels
            .insert(id.clone(), PanelHost::new(Vec::new(), true));
        zone.cancel_empty_close(&id);
        zone.set_open(true);
        Some(id)
    }

    pub fn can_add_empty_panel_right(&self, panel_id: &PanelId) -> bool {
        self.can_add_empty_panel_at(panel_id, Axis::Horizontal, false)
    }

    pub fn add_empty_panel_right(&mut self, panel_id: &PanelId) -> Option<PanelId> {
        self.add_empty_panel_at(panel_id, Axis::Horizontal, false)
    }

    pub fn can_add_empty_panel_below(&self, panel_id: &PanelId) -> bool {
        self.can_add_empty_panel_at(panel_id, Axis::Vertical, false)
    }

    pub fn add_empty_panel_below(&mut self, panel_id: &PanelId) -> Option<PanelId> {
        self.add_empty_panel_at(panel_id, Axis::Vertical, false)
    }
}
