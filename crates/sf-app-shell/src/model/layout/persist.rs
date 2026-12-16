use super::*;

impl DockLayout {
    pub fn capture(&self) -> sf_app_core::client_state::ZoneLayoutViewState {
        sf_app_core::client_state::ZoneLayoutViewState {
            version: sf_app_core::client_state::ZONE_LAYOUT_VERSION,
            bottom_span_left: self.bottom_span_left,
            bottom_span_right: self.bottom_span_right,
            zones: POSITIONS
                .into_iter()
                .map(|position| self.zone(position).capture())
                .collect(),
        }
    }

    pub fn restore<F>(
        saved: &sf_app_core::client_state::ZoneLayoutViewState,
        mut parse_tab: F,
    ) -> Option<Self>
    where
        F: FnMut(&sf_app_core::client_state::TabRef) -> Option<PanelTab>,
    {
        if saved.version != sf_app_core::client_state::ZONE_LAYOUT_VERSION {
            return None;
        }
        let mut zones = BTreeMap::new();
        for saved_zone in &saved.zones {
            let zone = Zone::restore(saved_zone, &mut parse_tab)?;
            if zones.insert(zone.position, zone).is_some() {
                return None;
            }
        }
        let model = Self {
            zones,
            next_id: 1,
            bottom_span_left: saved.bottom_span_left,
            bottom_span_right: saved.bottom_span_right,
        };
        model.valid().then_some(model)
    }
}
