use super::*;
use std::time::Duration;

#[test]
fn hiding_top_bar_keeps_it_mounted_until_the_animation_finishes() {
    let mut chrome = ChromeState::default();
    let start = Instant::now();
    assert!(!chrome.toggle_top_bar());
    assert!(chrome.top_mounted(start));
    assert!(chrome.top_height(start) > 0.0);
    let done = start + BAR_ANIMATION_DURATION + Duration::from_millis(1);
    chrome.finish(done);
    assert!(!chrome.top_mounted(done));
    assert_eq!(chrome.top_height(done), 0.0);
    assert_eq!(chrome.frame_top(done), 0.0);
}

#[test]
fn all_bars_off_removes_outer_padding_factor() {
    let mut chrome = ChromeState::default();
    chrome.toggle_top_bar();
    chrome.toggle_bottom_bar();
    let done =
        Instant::now() + BAR_ANIMATION_DURATION + BAR_ANIMATION_DURATION + Duration::from_millis(1);
    chrome.finish(done);
    assert_eq!(chrome.bar_factor(done), 0.0);
}

#[test]
fn window_controls_fade_in_only_while_the_top_bar_is_hidden() {
    let mut chrome = ChromeState::default();
    let now = Instant::now();
    assert_eq!(chrome.controls_opacity(now, true), 1.0);
    assert_eq!(chrome.controls_opacity(now, false), 0.0);
    chrome.set_controls_hovered(true);
    assert!(chrome.controls_mounted(now, false));
    let shown = now + CONTROLS_ANIMATION_DURATION + Duration::from_millis(1);
    chrome.finish(shown);
    assert!(chrome.controls_mounted(shown, false));
    assert_eq!(chrome.controls_opacity(shown, false), 1.0);
    chrome.set_controls_hovered(false);
    let hidden = shown + CONTROLS_ANIMATION_DURATION + Duration::from_millis(1);
    chrome.finish(hidden);
    assert!(!chrome.controls_mounted(hidden, false));
    assert_eq!(chrome.controls_opacity(hidden, false), 0.0);
}

#[test]
fn bottom_bar_height_is_clamped() {
    let mut chrome = ChromeState::default();
    chrome.set_bottom_bar_height(1.0);
    assert_eq!(
        chrome.layout().bottom_bar_height,
        ChromeLayout::MIN_BOTTOM_BAR_HEIGHT
    );
    chrome.set_bottom_bar_height(10_000.0);
    assert_eq!(
        chrome.layout().bottom_bar_height,
        ChromeLayout::MAX_BOTTOM_BAR_HEIGHT
    );
}
