use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::model::time::Instant;
use crate::view::motion::{Transition, cubic_bezier};
use crate::view::tokens;

use super::IconName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconState {
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedIconPart {
    PaneFill,
}

/// 24x24 viewBox 上の矩形パーツ。アニメーションできるのはここに宣言した幅だけ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectPartMotion {
    pub part: AnimatedIconPart,
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub closed_width: f32,
    pub open_width: f32,
}

/// アニメーションを許可したアイコン。アセットに `data-part` があっても、ここに無ければ動かない。
pub const ANIMATED_ICONS: &[IconName] = &[IconName::PanelToggle];

const PANEL_TOGGLE_PARTS: &[RectPartMotion] = &[RectPartMotion {
    part: AnimatedIconPart::PaneFill,
    x: 3.6,
    y: 3.6,
    height: 16.8,
    closed_width: 0.0,
    open_width: 5.4,
}];

fn part_width(part: &RectPartMotion, state: IconState) -> f32 {
    match state {
        IconState::Closed => part.closed_width,
        IconState::Open => part.open_width,
    }
}

pub fn animated_parts(name: IconName) -> &'static [RectPartMotion] {
    match name {
        IconName::PanelToggle => PANEL_TOGGLE_PARTS,
        _ => &[],
    }
}

fn icon_easing(progress: f32) -> f32 {
    cubic_bezier(0.215, 0.61, 0.355, 1.0, progress)
}

#[derive(Clone)]
pub struct IconMotion {
    inner: Rc<RefCell<IconMotionState>>,
}

struct IconMotionState {
    initialized: bool,
    widths: Vec<Transition<f32>>,
}

impl Default for IconMotion {
    fn default() -> Self {
        Self::new()
    }
}

impl IconMotion {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(IconMotionState {
                initialized: false,
                widths: Vec::new(),
            })),
        }
    }

    pub(super) fn sample(
        &self,
        name: IconName,
        state: IconState,
        now: Instant,
    ) -> (Vec<(RectPartMotion, f32)>, bool) {
        let parts = animated_parts(name);
        let mut inner = self.inner.borrow_mut();
        if !inner.initialized || inner.widths.len() != parts.len() {
            let duration = Duration::from_millis(tokens::motion::FAST_MS);
            inner.widths = parts
                .iter()
                .map(|part| {
                    Transition::new(
                        part_width(part, state),
                        now,
                        Duration::ZERO,
                        duration,
                        icon_easing,
                    )
                })
                .collect();
            inner.initialized = true;
            return (
                parts
                    .iter()
                    .map(|part| (*part, part_width(part, state)))
                    .collect(),
                false,
            );
        }
        for (transition, part) in inner.widths.iter_mut().zip(parts) {
            let _ = transition.sample(now, part_width(part, state));
        }
        let animating = inner
            .widths
            .iter()
            .any(|transition| transition.is_animating(now));
        let samples = parts
            .iter()
            .zip(inner.widths.iter())
            .map(|(part, transition)| (*part, transition.value_at(now)))
            .collect();
        (samples, animating)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset_bytes(name: IconName) -> &'static [u8] {
        name.asset().bytes
    }

    #[test]
    fn only_declared_icons_carry_animated_parts() {
        let carriers = IconName::ALL
            .iter()
            .copied()
            .filter(|name| {
                std::str::from_utf8(asset_bytes(*name)).is_ok_and(|raw| raw.contains("data-part="))
            })
            .collect::<Vec<_>>();
        assert_eq!(carriers, ANIMATED_ICONS);
    }

    #[test]
    fn panel_toggle_fill_starts_empty_and_uses_current_color() {
        let raw = std::str::from_utf8(asset_bytes(IconName::PanelToggle)).unwrap();
        assert!(raw.contains("data-part=\"pane-fill\""));
        assert!(raw.contains("fill=\"currentColor\""));
        assert!(raw.contains("width=\"0\""));
    }

    #[test]
    fn icon_motion_animates_only_the_declared_panel_fill() {
        let now = Instant::now();
        let motion = IconMotion::new();
        let (closed, animating) = motion.sample(IconName::PanelToggle, IconState::Closed, now);
        assert!(!animating);
        assert_eq!(closed[0].1, 0.0);

        let (opening, animating) = motion.sample(IconName::PanelToggle, IconState::Open, now);
        assert!(animating);
        assert_eq!(opening[0].1, 0.0);

        let later = now + Duration::from_millis(tokens::motion::FAST_MS / 2);
        let (middle, animating) = motion.sample(IconName::PanelToggle, IconState::Open, later);
        assert!(animating);
        assert!(middle[0].1 > 0.0 && middle[0].1 < 5.4);

        let done = now + Duration::from_millis(tokens::motion::FAST_MS);
        let (opened, animating) = motion.sample(IconName::PanelToggle, IconState::Open, done);
        assert!(!animating);
        assert_eq!(opened[0].1, 5.4);

        let (plain, animating) = motion.sample(IconName::Menu, IconState::Open, done);
        assert!(!animating);
        assert!(plain.is_empty());
    }
}
