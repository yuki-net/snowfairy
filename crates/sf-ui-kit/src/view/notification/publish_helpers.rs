use gpui::App;

use super::{Context, Event, Severity, Store};
use crate::model::time::SystemTime;

pub fn popup_by_default(kind: &str, severity: Severity) -> bool {
    matches!(
        kind,
        "host.connection_launcher_failed"
            | "window.creation_failed"
            | "workspace.persistence_failed"
    ) || severity == Severity::Error
}

#[cfg_attr(target_family = "wasm", allow(clippy::let_unit_value))]
pub fn publish(cx: &mut App, event: Event) {
    let target = cx.active_window().map(|window| window.window_id());
    let show_popup = popup_by_default(&event.kind, event.severity);
    let store = cx.default_global::<Store>();
    let id = store.publish(event);
    if show_popup && let Some(window) = target {
        store.popups.push((id, window));
        cx.spawn(async move |cx| {
            crate::view::timer::Timer::after(std::time::Duration::from_secs(6)).await;
            let _ = cx.update(|cx| {
                if cx
                    .global::<Store>()
                    .popups
                    .iter()
                    .any(|(current, _)| *current == id)
                {
                    cx.global_mut::<Store>().dismiss_popup(id);
                }
            });
        })
        .detach();
    }
}

pub fn publish_error(cx: &mut App, kind: &str, title: &str, message: String) {
    publish(
        cx,
        Event {
            id: 0,
            kind: kind.into(),
            severity: Severity::Error,
            title: title.into(),
            message,
            context: Context::default(),
            actions: Vec::new(),
            occurred_at: SystemTime::now(),
            read: false,
        },
    );
}
