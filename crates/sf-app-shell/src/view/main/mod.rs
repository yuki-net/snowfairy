use crate::ShellState;
use crate::ViewInstanceId;
use crate::{
    DraggedPanelTab, PanelDrop, PanelEdge, PanelHost, PanelId, PanelSpanTransition, PanelTab,
    PickerTarget, ResizeMode, ResizeTarget,
};
use crate::{
    model::ids as id,
    view::actions::*,
    view::commands::{InvokeCommand, UiCommand},
    view::extension_ui::{ActivationEvent, FeatureRegistry},
};
use gpui::{
    AnyElement, AnyView, App, ClickEvent, Context, CursorStyle, ElementId, FocusHandle, Focusable,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, SharedString,
    Window, div, point, prelude::*, px, relative,
};
use sf_protocol::extension_ui::{PanelScrollPolicy, UiSlot, ViewId, ZonePosition};
use sf_protocol::workspace::FileEntryKind;
use sf_ui_kit::localization::Localizer;
use sf_ui_kit::timer::Timer;
pub use sf_ui_kit::tokens;
use sf_ui_kit::{
    components::{
        Icon, IconName, ScrollAxis, ScrollState, SurfaceVariant, panel_content_with,
        scroll_viewport, text_empty_state,
    },
    theme,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

mod actions;
mod command_palette;
mod content;
mod customize;
mod footer;
mod header;
mod layout;
mod overlays;
mod panel_context;
mod panel_frame;
mod panel_tabs;
mod panel_tabs_items;
mod render;
mod resize;
mod resize_handles;
mod shell_more;
mod shell_status;
mod tab_context;
mod tab_drag;
mod tool_picker;
mod view_instances;

pub struct Shell {
    pub header_panels: Option<gpui::AnyView>,
    pub shell: ShellState,
    pub host: crate::model::window_group::HostId,
    pub group: Option<gpui::EntityId>,
    pub detached: bool,
    tab_drag: crate::view::tab_drag::TabDragState,
    drag_preview: Option<gpui::AnyWindowHandle>,
    tab_context: Option<(PanelId, PanelTab, Point<Pixels>)>,
    tab_mutations_blocked: bool,
    /// パネル外バーのカスタマイズ画面を開いているか。
    customize_open: bool,
    /// カスタマイズ画面で選択中の面。
    customize_surface: sf_protocol::extension_ui::ChromeSurface,
    /// カスタムショートカット作成画面を開いている面。
    custom_shortcut_picker: Option<sf_protocol::extension_ui::ChromeSurface>,
    tab_bounds: std::rc::Rc<RefCell<HashMap<PanelTab, gpui::Bounds<Pixels>>>>,
    _drag_keys: gpui::Subscription,
    _notifications: gpui::Subscription,
    pub zone_panel_bounds: RefCell<HashMap<ZonePosition, gpui::Bounds<Pixels>>>,
    pub panel_bounds: RefCell<HashMap<PanelId, gpui::Bounds<Pixels>>>,
    drop_target: Option<DropPreview>,
    pub zone_bounds: RefCell<HashMap<ZonePosition, gpui::Bounds<Pixels>>>,
    dock_geometry: RefCell<Option<crate::model::dock_geometry::DockGeometry>>,
    resize_handles: RefCell<HashMap<String, sf_ui_kit::components::ResizeHandle>>,
    icon_motions: RefCell<HashMap<String, sf_ui_kit::components::IconMotion>>,
    pub session: ShellPresentation,
    document_view: AnyView,
    focus_handle: FocusHandle,
    feature_registry: FeatureRegistry,
    extension_view_titles: HashMap<
        ViewId,
        (
            sf_app_core::state::ExtensionContributionSnapshot,
            String,
            sf_protocol::localization::MessageId,
        ),
    >,
    notification_center: gpui::Entity<sf_ui_kit::notification::Center>,
    hovered_notification: Option<u64>,
    quota_open: Option<sf_ui_kit::quota::QuotaProviderId>,
    chrome_context_menu: Option<(sf_protocol::extension_ui::ChromeSurface, Point<Pixels>)>,
    cinema_panel: Option<PanelId>,
    panel_context: Option<(PanelId, Point<Pixels>)>,
    status_popup: footer::StatusPopup,
    encoding_others_open: bool,
    encoding_confirm: Option<String>,
    goto_line_draft: String,
    goto_line_input: Option<gpui::Entity<sf_ui_kit::components::SearchInput>>,
    _goto_line_subscription: Option<gpui::Subscription>,
    goto_line_focus_pending: bool,
    _quota: gpui::Subscription,
    tool_picker_trigger_bounds: std::rc::Rc<RefCell<HashMap<String, gpui::Bounds<gpui::Pixels>>>>,
    branch_open: bool,
    branch_local_open: bool,
    branch_remote_open: bool,
    branch_query: String,
    branch_search: Option<gpui::Entity<sf_ui_kit::components::SearchInput>>,
    _branch_search_subscription: Option<gpui::Subscription>,
    locale: Localizer,
    languages: sf_protocol::language::LanguageRegistry,
    scroll_states: ShellScrollStates,
    status: String,
    /// 通常の status とは独立した警告。共有状態が古い可能性の表示に使う。
    warning: String,
}

#[derive(Clone, Debug, PartialEq)]
struct DropPreview {
    target: PanelDrop,
    invalid: bool,
    zone: ZonePosition,
    rect: Option<(f32, f32, f32, f32)>,
}

#[derive(Default)]
pub struct ShellPresentation {
    pub documents: Vec<sf_app_core::state::DocumentTab>,
    pub root: Option<std::path::PathBuf>,
    pub workspace_name: String,
    pub workspace_id: Option<String>,
    pub connection: Option<crate::ConnectionIdentity>,
    pub active: Option<sf_protocol::ids::DocumentId>,
    pub cursor: (usize, usize),
    pub line_ending: &'static str,
    pub encoding: sf_app_core::state::Encoding,
    pub recent_workspaces: Vec<std::path::PathBuf>,
}
impl ShellPresentation {
    fn tabs(&self) -> Vec<sf_app_core::state::DocumentTab> {
        self.documents.clone()
    }
    fn workspace_root(&self) -> Option<&std::path::Path> {
        self.root.as_deref()
    }
    fn workspace_name(&self) -> &str {
        &self.workspace_name
    }
    fn active_document_id(&self) -> Option<&sf_protocol::ids::DocumentId> {
        self.active.as_ref()
    }
    fn active_path(&self) -> Option<&std::path::Path> {
        self.documents
            .iter()
            .find(|tab| Some(&tab.id) == self.active.as_ref())
            .and_then(|tab| tab.path.as_deref())
    }
    fn display_name(&self) -> String {
        self.documents
            .iter()
            .find(|tab| Some(&tab.id) == self.active.as_ref())
            .map(|tab| tab.display_name.clone())
            .unwrap_or_else(|| "Untitled".into())
    }
    fn encoding(&self) -> sf_app_core::state::Encoding {
        self.encoding
    }
}

struct ShellScrollStates {
    panel_contents: RefCell<HashMap<PanelTab, ScrollState>>,
    panel_empty: RefCell<HashMap<crate::PanelId, ScrollState>>,
    panel_tabs: RefCell<HashMap<crate::PanelId, ScrollState>>,
    chrome_customizer: ScrollState,
    chrome_shortcuts: ScrollState,
}
impl Default for ShellScrollStates {
    fn default() -> Self {
        Self {
            panel_contents: RefCell::new(HashMap::new()),
            panel_empty: RefCell::new(HashMap::new()),
            panel_tabs: RefCell::new(HashMap::new()),
            chrome_customizer: ScrollState::new(),
            chrome_shortcuts: ScrollState::new(),
        }
    }
}
impl ShellScrollStates {
    fn panel_content(&self, tab: &PanelTab) -> ScrollState {
        self.panel_contents
            .borrow_mut()
            .entry(tab.clone())
            .or_default()
            .clone()
    }
    fn panel_empty(&self, panel_id: &crate::PanelId) -> ScrollState {
        self.panel_empty
            .borrow_mut()
            .entry(panel_id.clone())
            .or_default()
            .clone()
    }
    fn panel_tabs(&self, panel_id: &crate::PanelId) -> ScrollState {
        self.panel_tabs
            .borrow_mut()
            .entry(panel_id.clone())
            .or_default()
            .clone()
    }
    fn chrome_customizer(&self) -> ScrollState {
        self.chrome_customizer.clone()
    }
    fn chrome_shortcuts(&self) -> ScrollState {
        self.chrome_shortcuts.clone()
    }
}
impl gpui::EventEmitter<UiCommand> for Shell {}

#[cfg(all(test, debug_assertions))]
mod panel_scroll_tests {
    use super::*;
    #[test]
    fn panels_have_independent_scroll_state() {
        let states = ShellScrollStates::default();
        let a = crate::PanelId::new(2);
        let b = crate::PanelId::new(5);
        let first = states.panel_tabs(&a);
        let second = states.panel_tabs(&b);
        first.handle().set_offset(point(px(-80.0), px(0.0)));
        assert_eq!(second.handle().offset(), point(px(0.0), px(0.0)));
        assert!(first.shares_state_with(&states.panel_tabs(&a)));
        assert!(!first.shares_state_with(&second));
    }
}
impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

mod shell;
impl Shell {
    pub fn open_project(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::OpenWorkspace);
    }
}
impl Shell {
    pub fn open_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::OpenFile);
    }
}
impl Shell {
    pub fn save_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::Save);
    }
}
impl Shell {
    pub fn close_project(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::CloseWorkspace);
    }
}
impl Shell {
    pub fn create_new_folder(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::NewFolder);
    }
}
impl Shell {
    pub fn clone_from_git(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::CloneRepository);
    }
}
impl Shell {
    pub fn new_document(&mut self, _: &New, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::NewDocument);
    }
}
impl Shell {
    pub fn open(&mut self, _: &Open, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::OpenFile);
    }
}
impl Shell {
    pub fn save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::Save);
    }
    pub fn save_as(&mut self, _: &SaveAs, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::SaveAs);
    }
}
impl Shell {
    pub fn show_commands(&mut self, _: &ShowCommands, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::QuickSearch);
    }
}
impl Shell {
    pub fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::Cut);
    }
}
impl Shell {
    pub fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::Copy);
    }
}
impl Shell {
    pub fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::Paste);
    }
}

fn command_item(
    index: usize,
    label: String,
    shortcut: String,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(("command-palette-item", index))
        .h(px(31.0))
        .px_2()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .text_size(px(12.0))
        .text_color(theme::colors(cx).text_primary)
        .hover(|style| style.bg(theme::colors(cx).selection_row))
        .child(label)
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(10.0))
                .text_color(theme::colors(cx).text_tertiary)
                .child(shortcut),
        )
}
