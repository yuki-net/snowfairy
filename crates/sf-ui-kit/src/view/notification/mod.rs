use crate::model::time::SystemTime;

use gpui::{App, Context as GpuiContext, Render, Subscription, Window, div, prelude::*};
use sf_protocol::extension_ui::CommandId;

mod center;
mod item;
mod publish_helpers;
pub use center::Center;
#[cfg(test)]
use center::local_time;
pub use item::{NotificationPlacement, notification_item};
pub use publish_helpers::{popup_by_default, publish, publish_error};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub origin: Option<String>,
    pub host: Option<String>,
    pub workspace: Option<String>,
    pub task: Option<String>,
    pub worktree: Option<String>,
    pub session: Option<String>,
    pub resource: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub label: String,
    pub command: CommandId,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub id: u64,
    pub kind: String,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    pub context: Context,
    actions: Vec<Action>,
    pub occurred_at: SystemTime,
    pub read: bool,
}

impl Event {
    pub const MAX_ACTIONS: usize = 2;

    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    pub fn set_actions(&mut self, actions: impl IntoIterator<Item = Action>) {
        self.actions = actions.into_iter().take(Self::MAX_ACTIONS).collect();
    }
}

#[derive(Default)]
pub struct Store {
    next_id: u64,
    events: Vec<Event>,
    popups: Vec<(u64, gpui::WindowId)>,
}

impl gpui::Global for Store {}

const MAX_ACTIONS: usize = 2;
const MAX_HISTORY: usize = 200;

impl Severity {
    pub fn icon(self) -> crate::view::components::IconName {
        match self {
            Self::Info => crate::view::components::IconName::Info,
            Self::Warning => crate::view::components::IconName::CircleAlert,
            Self::Error => crate::view::components::IconName::Problems,
        }
    }

    pub fn label(self, locale: &crate::model::localization::Localizer) -> String {
        let key = match self {
            Self::Info => "notification.severity.info",
            Self::Warning => "notification.severity.warning",
            Self::Error => "notification.severity.error",
        };
        locale.resolve(&sf_protocol::localization::MessageId::new(key))
    }
}

impl Store {
    fn publish(&mut self, mut event: Event) -> u64 {
        event.actions.truncate(MAX_ACTIONS);
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("notification ID exhausted");
        event.id = self.next_id;
        event.read = false;
        self.events.push(event);
        if self.events.len() > MAX_HISTORY {
            let removed = self.events.remove(0).id;
            self.dismiss_popup(removed);
        }
        self.next_id
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn set_read(&mut self, id: u64, read: bool) {
        if let Some(event) = self.events.iter_mut().find(|event| event.id == id) {
            event.read = read;
        }
    }

    pub fn delete(&mut self, id: u64) {
        self.events.retain(|event| event.id != id);
        self.dismiss_popup(id);
    }

    pub fn popups_for(&self, window: gpui::WindowId) -> Vec<&Event> {
        self.popups
            .iter()
            .rev()
            .filter(|(_, target)| *target == window)
            .take(3)
            .filter_map(|(id, _)| self.events.iter().find(|event| event.id == *id))
            .collect()
    }

    pub fn dismiss_popup(&mut self, id: u64) {
        self.popups.retain(|(current, _)| *current != id);
    }
}

#[cfg(test)]
mod tests;
