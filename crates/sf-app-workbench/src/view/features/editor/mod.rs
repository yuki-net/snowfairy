use gpui::{
    App, Bounds, Context, CursorStyle, EntityInputHandler, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, UTF16Selection, Window,
    div, prelude::*, px,
};

use sf_app_shell::actions::*;
use sf_editor::client_adapter::{ClientSnapshot, ClientWorker, DocumentClient};
use sf_protocol::document::{Document, DocumentConnection, DocumentError};
use sf_protocol::ids::DocumentId;
use sf_ui_kit::components::ScrollState;
use sf_ui_kit::timer::Timer;
use std::{cell::Cell, cell::RefCell, collections::HashMap, ops::Range, rc::Rc, time::Duration};
mod actions;
mod ime;
mod interactions;
mod markdown;
mod markdown_controls;
use sf_editor::model::syntax;
use sf_ui_kit::components::{
    LineLayout, TextSurface, TextSurfaceSource, caret_bounds, index_for_position,
};
use sf_ui_kit::text_surface::{EditorInputKind, InputEdit, LineWidths};

pub enum EditorEvent {
    Snapshot(Box<ClientSnapshot>),
    Idle,
    Status(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkdownViewMode {
    Source,
    Preview,
    Split,
}

pub struct Editor {
    syntax_worker: ClientWorker<syntax::SyntaxCache>,
    syntax_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    syntax_busy: bool,
    syntax_lines: Option<syntax::Lines>,
    line_widths: LineWidths,
    session: Document,
    document_id: Option<DocumentId>,
    worker: ClientWorker<DocumentClient>,
    generation: u64,
    snapshot_sequence: u64,
    pub host: u64,
    pub excluded_documents: Vec<DocumentId>,
    pub only_documents: Option<Vec<DocumentId>>,
    recovery: bool,
    recovering: bool,
    enabled: bool,
    edit_epoch: Option<sf_editor::client_adapter::EditEpoch>,
    in_flight: usize,
    group_sync_pending: bool,
    /// 入力中で反映できなかった共有の active 文書。次の snapshot 受理で反映する。
    /// snapshot 全体ではなく選択だけを持つことで、より新しい snapshot に追い越されない。
    shared_active: DeferredSharedActive,
    sync_pending: bool,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    status: String,
    owner: Option<sf_protocol::ids::SessionId>,
    is_owner: bool,
    focus_handle: FocusHandle,
    is_selecting: bool,
    last_editor_bounds: Option<Bounds<Pixels>>,
    last_line_layouts: Vec<LineLayout>,
    editor_scroll: ScrollState,
    search_matches: Vec<Range<usize>>,
    views: HashMap<DocumentId, (Range<usize>, bool)>,
    scroll_positions: HashMap<DocumentId, gpui::Point<gpui::Pixels>>,
    markdown_modes: HashMap<DocumentId, MarkdownViewMode>,
    markdown_preview_scroll: ScrollState,
    markdown_split_ratio: f32,
    markdown_split_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    markdown_split_handle: sf_ui_kit::components::ResizeHandle,
    markdown_split_dragging: Rc<Cell<bool>>,
    markdown_controls_hovered: bool,
    markdown_hovered_option: Option<MarkdownViewMode>,
}

impl gpui::EventEmitter<EditorEvent> for Editor {}

/// Host の変更通知で走らせる同期操作。Web では複製のツリーを file_tree へ取り込み、
/// 取り直しは transport が行う。Desktop など push してこない接続先では、
/// 読み込み済みの directory だけを取り直す。
fn sync_operation() -> impl FnOnce(&mut DocumentClient) -> Result<(), String> + Send + 'static {
    |client| {
        client
            .editor
            .sync_file_tree()
            .map_err(|error| error.to_string())?;
        client
            .editor
            .refresh_loaded_directories()
            .map_err(|error| error.to_string())
    }
}

impl TextSurfaceSource for Editor {
    fn document(&self) -> &Document {
        &self.session
    }

    fn selected_range(&self) -> &Range<usize> {
        &self.selected_range
    }

    fn cursor_offset(&self) -> usize {
        Editor::cursor_offset(self)
    }

    fn content_width(&self) -> f32 {
        Editor::content_width(self)
    }

    fn search_matches(&self) -> &[Range<usize>] {
        &self.search_matches
    }

    fn for_each_syntax_span(
        &self,
        line_index: usize,
        visit: &mut dyn FnMut(&Range<usize>, &[syntect::parsing::Scope]),
    ) {
        let Some(spans) = self
            .syntax_lines
            .as_ref()
            .and_then(|lines| lines.get(line_index))
        else {
            return;
        };
        for span in spans.iter() {
            visit(&span.range, &span.scopes);
        }
    }

    fn scroll(&self) -> &ScrollState {
        &self.editor_scroll
    }

    fn surface_focus(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn record_layout(&mut self, bounds: Bounds<Pixels>, lines: Vec<LineLayout>) {
        self.last_editor_bounds = Some(bounds);
        self.last_line_layouts = lines;
    }
}

/// 入力中に保留した共有の active。
///
/// snapshot 全体を保留すると、入力完了時に届くより新しい snapshot に追い越されて
/// `accept_snapshot` の sequence 検査で拒否され、共有の active が失われる。
/// 選択だけを保留し、次に受理する snapshot の active を差し替える。
#[derive(Default)]
struct DeferredSharedActive(Option<DocumentId>);

impl DeferredSharedActive {
    /// 共有の active を保留する。入力中は本文も選択も変えない。
    fn defer(&mut self, id: Option<DocumentId>) {
        self.0 = id;
    }

    /// ユーザーが明示的に選んだので保留を捨てる。
    ///
    /// 後からの明示的なタブ選択は共有より優先する。捨てないと、その選択を
    /// 反映した snapshot を受理するときに保留中の active が上書きしてしまう。
    fn explicit_selection(&mut self) {
        self.0 = None;
    }

    /// 受理する snapshot の active に保留を反映する。共有側で閉じられた文書は選ばない。
    fn apply_to(
        &mut self,
        active: &mut Option<DocumentId>,
        tabs: &[sf_app_core::state::DocumentTab],
    ) {
        let Some(id) = self.0.take() else {
            return;
        };
        if tabs.iter().any(|tab| tab.id == id) {
            *active = Some(id);
        }
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.syntax_generation
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

mod document;
mod editing;
mod lifecycle;
mod render;
mod sync;
#[cfg(test)]
mod tests;
