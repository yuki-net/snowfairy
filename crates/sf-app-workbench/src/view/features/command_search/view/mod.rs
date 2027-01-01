use crate::view::time::{Duration, Instant};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Modifiers, Subscription, Window, actions, div,
    prelude::*, px,
};

use crate::view::{
    components::{
        Icon, IconName, ScrollAxis, ScrollState, SearchInput, SearchInputEvent, scroll_viewport,
    },
    features::command_search::{CommandSearchProvider, SearchItem, SearchProvider},
};
use sf_protocol::extension_ui::CommandId;
use sf_ui_kit::theme;

actions!(
    quick_search,
    [
        SearchBackspace,
        SearchDelete,
        SearchLeft,
        SearchRight,
        SearchSelectAll,
        SearchHome,
        SearchEnd,
        SearchPrevious,
        SearchNext,
        SearchConfirm,
        SearchDismiss,
    ]
);

const DOUBLE_SHIFT_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Default)]
pub(crate) struct DoubleShiftDetector {
    shift_down: bool,
    first_press: Option<Instant>,
}

impl DoubleShiftDetector {
    pub(crate) fn modifiers_changed(&mut self, modifiers: Modifiers, now: Instant) -> bool {
        let only_shift = modifiers.shift
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.platform
            && !modifiers.function;
        let rising_edge = only_shift && !self.shift_down;
        self.shift_down = modifiers.shift;
        if !rising_edge {
            return false;
        }

        if let Some(first_press) = self.first_press
            && now.saturating_duration_since(first_press) <= DOUBLE_SHIFT_INTERVAL
        {
            self.first_press = None;
            return true;
        }
        self.first_press = Some(now);
        false
    }

    pub(crate) fn normal_key_pressed(&mut self) {
        self.first_press = None;
    }

    pub(crate) fn reset(&mut self) {
        self.shift_down = false;
        self.first_press = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QuickSearchEvent {
    Execute(CommandId),
    SubmitPath(String),
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuickInputMode {
    Path,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SearchCategory {
    #[default]
    All,
    Actions,
    Files,
    Symbols,
    Text,
}

impl SearchCategory {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Actions,
        Self::Files,
        Self::Symbols,
        Self::Text,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::All => "quick-search.all",
            Self::Actions => "quick-search.actions",
            Self::Files => "quick-search.files",
            Self::Symbols => "quick-search.symbols",
            Self::Text => "quick-search.text",
        }
    }
    fn available(self) -> bool {
        matches!(self, Self::All | Self::Actions)
    }
}

type QuickSearchEventHandler = dyn Fn(QuickSearchEvent, &mut Window, &mut Context<QuickSearch>);

pub(crate) struct QuickSearch {
    focus_handle: FocusHandle,
    search: Entity<SearchInput>,
    _search_subscription: Subscription,
    pending_submit: bool,
    universal: bool,
    category: SearchCategory,
    locale: sf_ui_kit::localization::Localizer,
    path_title: Option<String>,
    input_mode: Option<QuickInputMode>,
    provider: CommandSearchProvider,
    matches: Vec<SearchItem>,
    selected_index: usize,
    on_event: Box<QuickSearchEventHandler>,
    results_scroll: ScrollState,
}

mod quick_search;
mod render;
#[cfg(test)]
mod tests;

fn previous_selection(current: usize, len: usize) -> Option<usize> {
    (len > 0).then(|| current.checked_sub(1).unwrap_or(len - 1))
}

fn next_selection(current: usize, len: usize) -> Option<usize> {
    (len > 0).then(|| (current + 1) % len)
}

fn selected_command(matches: &[SearchItem], selected_index: usize) -> Option<CommandId> {
    matches.get(selected_index).map(|item| item.command.clone())
}
