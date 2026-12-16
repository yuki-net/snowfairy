use super::*;

impl Zone {
    pub(crate) fn valid(&self) -> bool {
        let policy = crate::model::zone_policy::ZonePolicy::for_position(self.position);
        if !policy.accepts_count(self.panels.len()) || (policy.required && !self.open) {
            return false;
        }
        if !self.extent_ratio.is_finite() || self.extent_ratio <= 0.0 || self.extent_ratio > 1.0 {
            return false;
        }
        let mut ids = Vec::new();
        if let Some(layout) = &self.layout {
            if !layout.valid() {
                return false;
            }
            if let PanelLayout::Arrangement { axis, children, .. } = layout
                && (policy
                    .growth()
                    .is_none_or(|(expected, _)| expected != *axis)
                    || children
                        .iter()
                        .any(|child| !matches!(child, PanelLayout::Panel(_))))
            {
                return false;
            }
            layout.panels(&mut ids);
        }
        ids.len() == self.panels.len()
            && ids.iter().all(|id| {
                self.panels.get(id).is_some_and(|panel| {
                    (policy.keep_empty_panel
                        || !panel.tabs.is_empty()
                        || self.closing.contains_key(id))
                        && (!policy.required || panel.open)
                        && panel
                            .active
                            .as_ref()
                            .is_none_or(|tab| panel.tabs.contains(tab))
                })
            })
            && self.closing.keys().all(|id| self.panels.contains_key(id))
    }

    /// 遷移中の空Panelは永続状態から除く。閉鎖中の見た目は実行時状態のみ。
    pub(crate) fn capture(&self) -> sf_app_core::client_state::ZoneViewState {
        let mut stable = self.clone();
        let closing = stable.closing.keys().cloned().collect::<Vec<_>>();
        for id in closing {
            stable.finish_empty_close(&id);
        }
        sf_app_core::client_state::ZoneViewState {
            position: crate::model::layout::zone_position_name(stable.position).to_owned(),
            open: stable.open,
            extent_ratio: stable.extent_ratio,
            layout: stable.layout.as_ref().map(PanelLayout::capture),
            panels: stable
                .panels
                .iter()
                .map(
                    |(id, panel)| sf_app_core::client_state::ZonePanelViewState {
                        id: id.as_str(),
                        tabs: panel
                            .tabs
                            .iter()
                            .map(crate::model::layout::serialize_tab)
                            .collect(),
                        pinned_tabs: panel
                            .tabs
                            .iter()
                            .filter(|tab| panel.pinned.contains(*tab))
                            .map(crate::model::layout::serialize_tab)
                            .collect(),
                        active_tab: panel
                            .active
                            .as_ref()
                            .map(crate::model::layout::serialize_tab),
                        open: panel.requested_open(),
                    },
                )
                .collect(),
        }
    }

    /// 不正な配置は候補全体を拒否し、利用できないTabだけを取り除く。
    pub(crate) fn restore<F>(
        saved: &sf_app_core::client_state::ZoneViewState,
        parse_tab: &mut F,
    ) -> Option<Self>
    where
        F: FnMut(&sf_app_core::client_state::TabRef) -> Option<PanelTab>,
    {
        let position = crate::model::layout::zone_position(&saved.position)?;
        if crate::model::layout::zone_position_name(position) != saved.position
            || !saved.extent_ratio.is_finite()
            || saved.extent_ratio <= 0.0
            || saved.extent_ratio > 1.0
        {
            return None;
        }
        let layout = match &saved.layout {
            Some(layout) => Some(PanelLayout::restore(layout)?),
            None => None,
        };
        let mut panels = std::collections::BTreeMap::new();
        let mut seen = std::collections::HashSet::new();
        for item in &saved.panels {
            let id = PanelId::parse(&item.id)?;
            let mut tabs = Vec::new();
            for raw in &item.tabs {
                let Some(tab) = parse_tab(raw) else { continue };
                if !seen.insert(tab.instance_id()) {
                    return None;
                }
                tabs.push(tab);
            }
            let active = item
                .active_tab
                .as_ref()
                .and_then(&mut *parse_tab)
                .filter(|tab| tabs.contains(tab))
                .or_else(|| tabs.first().cloned());
            let mut panel = PanelHost::new(tabs, item.open);
            panel.active = active;
            let pinned = panel
                .tabs
                .iter()
                .filter(|tab| {
                    item.pinned_tabs
                        .iter()
                        .any(|reference| crate::model::layout::tab_refers_to(reference, tab))
                })
                .cloned()
                .collect::<Vec<_>>();
            for tab in pinned {
                panel.set_pinned(&tab, true);
            }
            panel.set_open_immediate(item.open);
            if panels.insert(id, panel).is_some() {
                return None;
            }
        }
        let mut zone = Self {
            position,
            layout,
            panels,
            open: saved.open,
            extent_ratio: saved.extent_ratio,
            closing: Default::default(),
            hiding: Default::default(),
            transition: None,
        };
        let mut ids = Vec::new();
        if let Some(layout) = &zone.layout {
            if !layout.valid() {
                return None;
            }
            layout.panels(&mut ids);
        }
        if ids.len() != zone.panels.len() || ids.iter().any(|id| !zone.panels.contains_key(id)) {
            return None;
        }
        let empty = zone
            .panels
            .iter()
            .filter(|(_, panel)| {
                panel.tabs.is_empty()
                    && !crate::model::zone_policy::ZonePolicy::for_position(position)
                        .keep_empty_panel
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for id in empty {
            zone.begin_empty_close(&id, sf_ui_kit::time::Instant::now());
            zone.finish_empty_close(&id);
        }
        zone.valid().then_some(zone)
    }
}
