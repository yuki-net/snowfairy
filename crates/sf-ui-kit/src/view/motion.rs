//! 限られた範囲で使う時間遷移とイージング。

use std::time::Duration;

use gpui::Rgba;

use crate::model::time::Instant;

pub type Easing = fn(f32) -> f32;

pub fn ease_in_out(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// CSS の `cubic-bezier(x1, y1, x2, y2)` と同じ曲線を返す。
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, progress: f32) -> f32 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let sample_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let sample_y = |t: f32| ((ay * t + by) * t + cy) * t;
    let derivative_x = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;

    let mut t = progress;
    for _ in 0..8 {
        let error = sample_x(t) - progress;
        if error.abs() < 1e-5 {
            return sample_y(t);
        }
        let slope = derivative_x(t);
        if slope.abs() < 1e-6 {
            break;
        }
        t = (t - error / slope).clamp(0.0, 1.0);
    }
    let mut low = 0.0;
    let mut high = 1.0;
    t = progress;
    for _ in 0..24 {
        let error = sample_x(t) - progress;
        if error.abs() < 1e-5 {
            break;
        }
        if error < 0.0 {
            low = t;
        } else {
            high = t;
        }
        t = (low + high) / 2.0;
    }
    sample_y(t)
}

pub trait Interpolate: Copy + PartialEq {
    fn interpolate(self, target: Self, progress: f32) -> Self;
}

impl Interpolate for f32 {
    fn interpolate(self, target: Self, progress: f32) -> Self {
        self + (target - self) * progress
    }
}

impl Interpolate for Rgba {
    fn interpolate(self, target: Self, progress: f32) -> Self {
        Self {
            r: self.r.interpolate(target.r, progress),
            g: self.g.interpolate(target.g, progress),
            b: self.b.interpolate(target.b, progress),
            a: self.a.interpolate(target.a, progress),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Transition<T: Interpolate> {
    pub from: T,
    pub target: T,
    pub started: Instant,
    delay: Duration,
    duration: Duration,
    easing: Easing,
}

impl<T: Interpolate> Transition<T> {
    pub fn new(
        initial: T,
        now: Instant,
        delay: Duration,
        duration: Duration,
        easing: Easing,
    ) -> Self {
        Self {
            from: initial,
            target: initial,
            started: now,
            delay,
            duration,
            easing,
        }
    }

    pub fn value_at(&self, now: Instant) -> T {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed <= self.delay {
            return self.from;
        }
        if elapsed >= self.delay + self.duration {
            return self.target;
        }
        let progress =
            (elapsed - self.delay).as_secs_f32() / self.duration.as_secs_f32().max(f32::EPSILON);
        self.from.interpolate(self.target, (self.easing)(progress))
    }

    pub fn sample(&mut self, now: Instant, target: T) -> T {
        let current = self.value_at(now);
        if self.target != target {
            self.from = current;
            self.target = target;
            self.started = now;
        }
        current
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.from != self.target
            && now.saturating_duration_since(self.started) < self.delay + self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn cubic_bezier_matches_linear_and_endpoints() {
        assert_eq!(cubic_bezier(0.0, 0.0, 1.0, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier(0.0, 0.0, 1.0, 1.0, 0.5), 0.5);
        assert_eq!(cubic_bezier(0.0, 0.0, 1.0, 1.0, 1.0), 1.0);
    }

    #[test]
    fn icon_curve_is_monotonic_and_decelerates() {
        let mut previous = 0.0;
        for step in 1..=20 {
            let value = cubic_bezier(0.215, 0.61, 0.355, 1.0, step as f32 / 20.0);
            assert!(value >= previous);
            previous = value;
        }
        assert!(previous > 0.99);
    }

    #[test]
    fn transition_waits_then_eases_and_preserves_current_value() {
        let start = Instant::now();
        let delay = Duration::from_millis(50);
        let duration = Duration::from_millis(150);
        let mut transition = Transition::new(0.0, start, delay, duration, ease_in_out);
        assert_eq!(transition.sample(start, 1.0), 0.0);
        assert_eq!(transition.sample(start + delay, 1.0), 0.0);
        let middle = start + delay + duration / 2;
        let value = transition.sample(middle, 1.0);
        assert!((value - 0.5).abs() < 1e-4);
        assert!(transition.is_animating(middle));
        assert_eq!(transition.sample(middle, 0.0), value);
        assert_eq!(transition.sample(middle + delay + duration, 0.0), 0.0);
        assert!(!transition.is_animating(middle + delay + duration));
    }
}
