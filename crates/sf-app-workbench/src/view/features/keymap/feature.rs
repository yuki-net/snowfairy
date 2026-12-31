use crate::view::features::id as ids;
use gpui::{App, AppContext, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use sf_protocol::extension_ui::CommandId;
use sf_ui_kit::components::{ScrollState, SearchInput, SearchInputEvent};
use sf_ui_kit::localization::Localizer;

use super::keystroke::{keystroke_from_event, keystroke_label, normalize_keystroke};
use crate::view::keymap::{KeymapRegistry, gpui as keymap_gpui};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeymapRowModel {
    pub(super) command_id: String,
    pub(super) label_key: &'static str,
    pub(super) label: String,
    pub(super) bindings: Vec<String>,
    pub(super) overridden: bool,
}

#[derive(Clone, Debug)]
pub(super) struct CaptureTarget {
    pub(super) command_id: String,
    pub(super) index: Option<usize>,
}

pub(crate) struct KeymapFeature {
    pub(super) search: Entity<SearchInput>,
    query: String,
    _search_subscription: Subscription,
    pub(super) selected: Option<String>,
    pub(super) menu_command: Option<String>,
    pub(super) capture: Option<CaptureTarget>,
    pub(super) draft: String,
    pub(super) dialog_focused: bool,
    pub(super) scroll: ScrollState,
    pub(super) focus: FocusHandle,
}

impl Focusable for KeymapFeature {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

pub(super) fn localizer(cx: &App) -> Localizer {
    let mut locale = Localizer::bundled();
    if let Some(coordinator) =
        sf_app_shell::runtime::settings_coordinator::SettingsCoordinator::try_shared(cx)
    {
        let values = coordinator.read(cx).values.clone();
        let _ = locale.set_active(&values.locale());
    }
    locale
}

pub(super) fn translate(locale: &Localizer, key: &str) -> String {
    locale.resolve(&sf_protocol::localization::MessageId::new(key))
}

fn default_ui_bindings(command: &sf_app_shell::chrome::declaration::BuiltinCommand) -> Vec<String> {
    if let Some(first) = command.shortcuts.first()
        && let Some(token) = first.split_whitespace().next()
        && !token.is_empty()
    {
        return vec![token.to_owned()];
    }
    match command.id {
        ids::COMMAND_CUT => vec!["ctrl-x".to_owned()],
        ids::COMMAND_COPY => vec!["ctrl-c".to_owned()],
        ids::COMMAND_PASTE => vec!["ctrl-v".to_owned()],
        _ => Vec::new(),
    }
}

fn current_ui_bindings(registry: &KeymapRegistry, command: &CommandId) -> Vec<String> {
    registry.override_keystrokes(command).unwrap_or_else(|| {
        sf_app_shell::chrome::declaration::find_command(command.as_str())
            .map(default_ui_bindings)
            .unwrap_or_default()
    })
}

impl KeymapFeature {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let locale = localizer(cx);
        let placeholder = translate(&locale, "keymap.search.placeholder");
        let search = cx.new(|cx| SearchInput::new(&placeholder, cx));
        let subscription = cx.subscribe(&search, |this, _, event, cx| {
            let SearchInputEvent::Changed(text) = event else {
                return;
            };
            this.query = text.clone();
            this.menu_command = None;
            cx.notify();
        });
        Self {
            search,
            query: String::new(),
            _search_subscription: subscription,
            selected: None,
            menu_command: None,
            capture: None,
            draft: String::new(),
            dialog_focused: false,
            scroll: ScrollState::default(),
            focus: cx.focus_handle(),
        }
    }

    pub(super) fn rows(&self, locale: &Localizer, cx: &mut App) -> Vec<KeymapRowModel> {
        let registry = KeymapRegistry::active(cx);
        let mut rows = sf_app_shell::chrome::declaration::BUILTIN_COMMANDS
            .iter()
            .filter(|command| !command.id.starts_with("snowfairy.command.dev."))
            .map(|command| {
                let id = CommandId::new(command.id);
                KeymapRowModel {
                    command_id: command.id.to_owned(),
                    label_key: command.label,
                    label: translate(locale, command.label),
                    bindings: current_ui_bindings(registry, &id),
                    overridden: registry.override_keystrokes(&id).is_some(),
                }
            })
            .collect::<Vec<_>>();
        rows.sort_by(|left, right| left.label.to_lowercase().cmp(&right.label.to_lowercase()));
        let query = self.query.trim().to_lowercase();
        if query.is_empty() {
            return rows;
        }
        rows.into_iter()
            .filter(|row| {
                row.label.to_lowercase().contains(&query)
                    || row
                        .bindings
                        .iter()
                        .any(|binding| keystroke_label(binding).to_lowercase().contains(&query))
            })
            .collect()
    }

    pub(super) fn select_row(&mut self, command_id: String, cx: &mut Context<Self>) {
        self.selected = Some(command_id);
        cx.notify();
    }

    pub(super) fn open_menu(&mut self, command_id: String, cx: &mut Context<Self>) {
        self.menu_command = Some(command_id);
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_command.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn begin_capture(
        &mut self,
        command_id: String,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.menu_command = None;
        self.capture = Some(CaptureTarget { command_id, index });
        self.draft.clear();
        self.dialog_focused = false;
        cx.notify();
    }

    pub(super) fn cancel_capture(&mut self, cx: &mut Context<Self>) {
        if self.capture.take().is_some() {
            self.draft.clear();
            self.dialog_focused = false;
            cx.notify();
        }
    }

    fn apply_update(
        &mut self,
        update: impl FnOnce(&mut KeymapRegistry) + 'static,
        cx: &mut Context<Self>,
    ) {
        let result = keymap_gpui::update_keymap(cx, update);
        if result.is_ok() {
            cx.refresh_windows();
        }
        cx.notify();
    }

    pub(super) fn apply_keystroke(&mut self, raw: String, cx: &mut Context<Self>) {
        let Some(target) = self.capture.take() else {
            return;
        };
        let keystroke = normalize_keystroke(&raw);
        if keystroke.is_empty() {
            return;
        }
        self.draft.clear();
        self.dialog_focused = false;
        let command = CommandId::new(target.command_id);
        self.apply_update(
            move |registry| {
                let mut current = current_ui_bindings(registry, &command);
                match target.index {
                    None => {
                        if !current.contains(&keystroke) {
                            current.push(keystroke);
                        }
                    }
                    Some(index) => {
                        if let Some(slot) = current.get_mut(index) {
                            *slot = keystroke;
                        }
                    }
                }
                registry.set_override_bindings(&command, current);
            },
            cx,
        );
    }

    pub(super) fn remove_binding(
        &mut self,
        command_id: String,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.menu_command = None;
        self.apply_update(
            move |registry| {
                let command = CommandId::new(command_id.as_str());
                let current = current_ui_bindings(registry, &command);
                let next = current
                    .into_iter()
                    .enumerate()
                    .filter(|(slot, _)| *slot != index)
                    .map(|(_, binding)| binding)
                    .collect();
                registry.set_override_bindings(&command, next);
            },
            cx,
        );
    }

    pub(super) fn reset_bindings(&mut self, command_id: String, cx: &mut Context<Self>) {
        self.menu_command = None;
        self.apply_update(
            move |registry| {
                registry.reset_override(&CommandId::new(command_id.as_str()));
            },
            cx,
        );
    }

    pub(super) fn capture_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.to_lowercase();
        cx.stop_propagation();
        if key == "escape" {
            self.cancel_capture(cx);
            return;
        }
        if key == "enter" {
            if !self.draft.is_empty() {
                let draft = self.draft.clone();
                self.apply_keystroke(draft, cx);
            }
            return;
        }
        if let Some(raw) = keystroke_from_event(&event.keystroke) {
            self.draft = raw;
            cx.notify();
        }
    }
}
