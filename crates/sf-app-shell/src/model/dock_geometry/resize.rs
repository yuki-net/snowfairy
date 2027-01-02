use super::*;

impl DockGeometry {
    pub fn zone_resize(&self, position: ZonePosition, x: f32, y: f32) -> Option<(f32, f32)> {
        let main = self.zones.get(&ZonePosition::Main)?;
        let left = self.zones.get(&ZonePosition::Left);
        let right = self.zones.get(&ZonePosition::Right);
        let bottom = self.zones.get(&ZonePosition::Bottom);
        let raw_width =
            main.width + left.map_or(0.0, |rect| rect.width) + right.map_or(0.0, |rect| rect.width);
        let raw_height = main.height + bottom.map_or(0.0, |rect| rect.height);
        match position {
            ZonePosition::Left => {
                let (origin, maximum) = left.map_or_else(
                    || (main.x, (raw_width - self.gap).max(1.0)),
                    |rect| (rect.x, raw_width.max(1.0)),
                );
                Some((x - origin - self.gap / 2.0, maximum))
            }
            ZonePosition::Right => {
                let (origin, maximum) = right.map_or_else(
                    || (main.x + main.width, (raw_width - self.gap).max(1.0)),
                    |rect| (rect.x + rect.width, raw_width.max(1.0)),
                );
                Some((origin - x - self.gap / 2.0, maximum))
            }
            ZonePosition::Bottom => {
                let (origin, maximum) = bottom.map_or_else(
                    || (main.y + main.height, (raw_height - self.gap).max(1.0)),
                    |rect| (rect.y + rect.height, raw_height.max(1.0)),
                );
                Some((origin - y - self.gap / 2.0, maximum))
            }
            ZonePosition::Main => None,
        }
    }
}
