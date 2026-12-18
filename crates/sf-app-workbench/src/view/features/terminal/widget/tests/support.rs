use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::TestAppContext;
use sf_protocol::ids::ConversationId;
use sf_protocol::terminal::{
    TerminalBackend, TerminalError, TerminalEvent, TerminalId, TerminalInput, TerminalSize,
    TerminalSnapshot, TerminalStatus,
};
use sf_terminal::state::TerminalSession;
use sf_ui_kit::components::CellGridMetrics;

use crate::view::features::terminal::TerminalFeature;
use crate::view::features::terminal::widget::*;

#[derive(Default)]
pub(super) struct StubBackend {
    pub(super) terminated: AtomicUsize,
    /// attach が返す画面。内容のある Terminal を組み立てるために使う。
    snapshot: std::sync::Mutex<Option<TerminalSnapshot>>,
}

impl TerminalBackend for StubBackend {
    fn start(&self, _: &Path, _: u16, _: u16) -> Result<TerminalId, TerminalError> {
        Ok(TerminalId::new("terminal-0"))
    }
    fn attach(&self, _: &Path, _: &TerminalId) -> Result<TerminalSnapshot, TerminalError> {
        self.snapshot
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| TerminalError::new("attach unavailable"))
    }
    fn input(&self, _: &TerminalId, _: &TerminalInput) -> Result<(), TerminalError> {
        Ok(())
    }
    fn resize(&self, _: &TerminalId, _: u16, _: u16) -> Result<(), TerminalError> {
        Ok(())
    }
    fn drain(&self, _: &TerminalId) -> Result<Vec<TerminalEvent>, TerminalError> {
        Ok(Vec::new())
    }
    fn terminate(&self, _: &TerminalId) -> Result<(), TerminalError> {
        self.terminated.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    fn claim(&self, _: &TerminalId) -> Result<(), TerminalError> {
        Ok(())
    }
}

pub(super) fn snapshot(id: &str) -> TerminalSnapshot {
    TerminalSnapshot::empty(
        TerminalId::new(id),
        "workspace".into(),
        TerminalStatus::Running,
        TerminalSize::new(80, 24),
    )
}

pub(super) fn open_feature<'a>(
    cx: &'a mut TestAppContext,
    backend: &Arc<StubBackend>,
) -> (
    gpui::Entity<TerminalFeature>,
    &'a mut gpui::VisualTestContext,
) {
    open_session(cx, TerminalSession::new(backend.clone()))
}

pub(super) fn open_session(
    cx: &mut TestAppContext,
    session: TerminalSession,
) -> (gpui::Entity<TerminalFeature>, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    cx.add_window_view(|_, cx| {
        TerminalFeature::test_new(
            session,
            Some("workspace".into()),
            ConversationId::new("task-a"),
            cx,
        )
    })
}

pub(super) fn draw(visual: &mut gpui::VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

/// 文字を 1 セルずつ並べた行を作る。
pub(super) fn cells_row(columns: u16, text: &str) -> sf_protocol::terminal::TerminalRow {
    let mut row = sf_protocol::terminal::TerminalRow::empty(columns);
    for (column, character) in text.chars().enumerate() {
        row.cells[column].text = character.to_string();
    }
    row
}

/// 内容のある Terminal をセッション経由で用意する。後の投影でも画面が消えない。
pub(super) fn open_terminal<'a>(
    cx: &'a mut TestAppContext,
    lines: &[&str],
    cursor: sf_protocol::terminal::TerminalCursor,
) -> (
    gpui::Entity<TerminalFeature>,
    &'a mut gpui::VisualTestContext,
) {
    let mut terminal = snapshot("terminal-0");
    for (index, text) in lines.iter().enumerate() {
        terminal.screen.rows[index] = cells_row(80, text);
    }
    terminal.screen.cursor = cursor;
    let backend = Arc::new(StubBackend::default());
    *backend.snapshot.lock().unwrap() = Some(terminal);
    let mut session = TerminalSession::new(backend);
    session.start(Path::new("workspace"), 80, 24).unwrap();
    let (feature, visual) = open_session(cx, session);
    visual.simulate_resize(gpui::size(px(1_000.0), px(600.0)));
    (feature, visual)
}

pub(super) fn metrics(
    feature: &gpui::Entity<TerminalFeature>,
    visual: &mut gpui::VisualTestContext,
) -> CellGridMetrics {
    feature
        .read_with(visual, |feature, _| feature.last_metrics.clone())
        .expect("描画で寸法が決まっている")
}

/// セル中心のウィンドウ座標。`origin` はグリッドの左上。
pub(super) fn cell_center(
    origin: gpui::Point<gpui::Pixels>,
    metrics: &CellGridMetrics,
    row: u16,
    column: u16,
) -> gpui::Point<gpui::Pixels> {
    gpui::point(
        origin.x + gpui::px((f32::from(column) + 0.5) * f32::from(metrics.cell_width)),
        origin.y + gpui::px((f32::from(row) + 0.5) * f32::from(metrics.row_height)),
    )
}
