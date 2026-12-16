//! Workbench shell: layout, panel state and window presentation shared by clients.
//!
//! The shell owns panel/layout state and the GPUI presentation around it. Feature
//! implementations (views and their domain binding) live in the feature crates
//! (`sf-editor` / `sf-files` / `sf-terminal`) and are supplied through the feature
//! registry. The GPUI-free client state lives in `sf-app-core`; the runtime the
//! shell itself owns lives in `runtime`.

// edition 2024 では `mod main;` の special_module_name 警告が crate 単位で出るため、
// crate 全体で許可する（item への #[allow] では間に合わない）。`mod main;` を持てるのは
// lib crate だけなので、この許可は lib crate にだけ適用される。
#![allow(special_module_name)]

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

mod model;
mod state;
#[cfg(test)]
mod test_support;
mod view;

pub use model::layout::{DockLayout, PanelDrop};
pub use model::panel::PanelHost;
pub use model::panel_layout::PanelEdge;
pub use model::tab_state::{PanelId, PanelTab, ViewInstanceId};
pub use state::{
    HeaderMenuSection, PanelSpanTransition, PickerTarget, ResizeMode, ResizeTarget, ShellState,
};
pub use view::commands::InvokeCommand;
pub use view::tab_drag::DraggedPanelTab;

/// Workspace selection candidate shown in the connection menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceOption {
    pub id: String,
    pub name: String,
}

/// Display data for the connected Host shown by the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectionIdentity {
    pub host_name: Option<String>,
    pub host_id: Option<String>,
    /// 表示用の接続先。`127.0.0.1:<port>` のようにポート込みで持つ。
    pub address: Option<String>,
    /// Present when the UI owns the Host-side workspace name (for example Web).
    pub workspace_name: Option<String>,
    pub workspace_id: Option<String>,
    /// Whether this connection can switch workspaces.
    pub can_switch: bool,
    /// Switch candidates. Kept as returned by `workspace.list`.
    pub workspaces: Vec<WorkspaceOption>,
}

/// Shortcut label lookup supplied by the client keymap implementation.
pub type ShortcutLabelFn = fn(&gpui::App, &sf_protocol::extension_ui::CommandId) -> String;

/// Keymap adapter registered by `sf-app-workbench`. The shell must not depend on the
/// keymap crate because the keymap binds desktop-only actions.
#[derive(Clone, Copy, Default)]
pub struct ShortcutLabels(pub Option<ShortcutLabelFn>);

impl gpui::Global for ShortcutLabels {}

/// Returns the display label for a command, or an empty string when no keymap is
/// registered (for example in shell unit tests).
pub fn shortcut_label(cx: &gpui::App, command: &sf_protocol::extension_ui::CommandId) -> String {
    cx.try_global::<ShortcutLabels>()
        .and_then(|labels| labels.0)
        .map(|label| label(cx, command))
        .unwrap_or_default()
}

/// DevTool toggle supplied by the native client. The shell must not depend on
/// `devtools` (sf-app-workbench/src/view/devtools) directly because devtools inspects the desktop root.
pub type DevtoolsToggleFn = fn(&mut gpui::Window, &mut gpui::App) -> Result<bool, String>;

#[derive(Clone, Copy, Default)]
pub struct DevtoolsToggle(pub Option<DevtoolsToggleFn>);

impl gpui::Global for DevtoolsToggle {}

pub fn toggle_devtools(window: &mut gpui::Window, cx: &mut gpui::App) -> Result<bool, String> {
    cx.try_global::<DevtoolsToggle>()
        .and_then(|toggle| toggle.0)
        .map(|toggle| toggle(window, cx))
        .unwrap_or(Ok(false))
}

/// 画面全体の物理座標。異なる DPI の Window 間で論理座標を混ぜない。
#[derive(Clone, Copy, Debug)]
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}
pub use model::file_display;
pub use model::ids;
pub use model::panel_transition;
pub use model::window_group;
pub use model::workbench;
pub use view::actions;
pub use view::chrome;
pub use view::command_search;
pub use view::commands;
pub use view::drag_preview;
pub use view::extension_ui;
pub use view::main;
pub use view::platform;
pub use view::runtime;
pub use view::screen;
pub use view::view_state;
