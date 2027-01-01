use super::*;

impl DockGeometry {
    #[cfg(test)]
    pub fn single_zone(layout: &DockLayout, position: ZonePosition, size: (f32, f32)) -> Self {
        let frame = DockRect {
            x: 0.0,
            y: 0.0,
            width: size.0.max(0.0),
            height: size.1.max(0.0),
        };
        Self::from_zones(
            layout,
            frame,
            BTreeMap::from([(position, frame)]),
            f32::from(sf_ui_kit::tokens::spacing::GAP),
        )
    }

    pub(super) fn from_zones(
        layout: &DockLayout,
        frame: DockRect,
        zones: BTreeMap<ZonePosition, DockRect>,
        gap: f32,
    ) -> Self {
        let mut panels = BTreeMap::new();
        let mut panel_boundaries = Vec::new();
        for (position, rect) in &zones {
            let zone = layout.zone(*position);
            for id in layout.panel_ids().into_iter().filter(|id| {
                layout
                    .zone_for_panel(id)
                    .is_some_and(|zone| zone == *position)
            }) {
                if let Some((x, y, width, height)) =
                    zone.visual_panel_rect(&id, (rect.width, rect.height), gap)
                {
                    panels.insert(
                        id,
                        DockRect {
                            x: rect.x + x,
                            y: rect.y + y,
                            width,
                            height,
                        },
                    );
                }
            }
            panel_boundaries.extend(
                zone.visual_boundaries((rect.width, rect.height), gap)
                    .into_iter()
                    .map(|(first, second, axis, local, available)| PanelBoundary {
                        zone: *position,
                        first,
                        second,
                        axis,
                        rect: DockRect {
                            x: rect.x + local.0,
                            y: rect.y + local.1,
                            width: local.2,
                            height: local.3,
                        },
                        available,
                    }),
            );
        }
        Self {
            frame,
            frame_margin: 0.0,
            zones,
            panels,
            panel_boundaries,
            gap,
            bottom_band: 0.0,
        }
    }
}
