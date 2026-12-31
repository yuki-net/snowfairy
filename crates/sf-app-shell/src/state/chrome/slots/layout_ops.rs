use super::*;

impl ChromeState {
    pub fn set_toolbar_columns(&mut self, surface: ChromeSurface, columns: u8) -> bool {
        let columns = columns.min(2);
        match surface {
            ChromeSurface::LeftBar => {
                self.layout.left_toolbar_columns = columns;
                true
            }
            ChromeSurface::RightBar => {
                self.layout.right_toolbar_columns = columns;
                true
            }
            ChromeSurface::BottomBar => {
                let open = columns > 0;
                if self.layout.bottom_bar == open {
                    return false;
                }
                let now = Instant::now();
                let full = self.layout.bottom_bar_height;
                let from = self.bottom_height(now);
                let open = self.layout.toggle_bottom_bar();
                self.bottom = Some(Transition::new(
                    from,
                    if open { full } else { 0.0 },
                    BAR_ANIMATION_DURATION,
                ));
                true
            }
            ChromeSurface::TopBar => false,
        }
    }

    pub fn reset_slots(&mut self) {
        self.layout.slots.clear();
        self.layout.custom_shortcuts.clear();
        self.layout.left_toolbar_columns = 0;
        self.layout.right_toolbar_columns = 0;
    }

    pub fn reset_layout(&mut self) {
        self.reset_slots();
        if !self.layout.bottom_bar {
            let now = Instant::now();
            let full = self.layout.bottom_bar_height;
            let from = self.bottom_height(now);
            self.layout.bottom_bar = true;
            self.bottom = Some(Transition::new(from, full, BAR_ANIMATION_DURATION));
        }
    }

    /// パレットから項目を面・領域へ置く。未実体化の項目もこの入口で追加する。
    pub fn place_slot(
        &mut self,
        id: &str,
        surface: ChromeSurface,
        region: ChromeRegion,
        before: Option<&str>,
    ) -> bool {
        self.ensure_materialized();
        if !self.layout.slots.iter().any(|placement| placement.id == id) {
            let Some(slot) = self
                .materialized_slots()
                .into_iter()
                .find(|slot| slot.id == id)
            else {
                return false;
            };
            self.layout.slots.push(slot.placement());
        }
        self.move_slot(id, surface, region, before)
    }
}
