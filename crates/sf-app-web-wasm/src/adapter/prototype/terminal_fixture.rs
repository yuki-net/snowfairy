use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, MutexGuard},
};

use sf_protocol::terminal::{
    TerminalBackend, TerminalColor, TerminalCursor, TerminalError, TerminalEvent, TerminalId,
    TerminalInput, TerminalModes, TerminalRow, TerminalScreen, TerminalSize, TerminalSnapshot,
    TerminalStatus,
};

use super::PrototypeBackend;

const PROMPT_PATH: &str = r"C:\Users\yukid\GitHub-Project\rectime-2026\rec";
const PROMPT_TAIL: &str = "watch>";
const BANNER: &str = "PowerShell 7.6.11";
const PROMPT_LINES: usize = 5;

/// デモ用の固定 Terminal セッション。HTML モックの PowerShell 表示と同じ内容を返す。
pub(crate) struct MockTerminal {
    state: Mutex<MockTerminalState>,
}

#[derive(Default)]
struct MockTerminalState {
    next: u64,
    terminals: HashMap<String, TerminalSnapshot>,
    pending: Vec<(TerminalId, TerminalEvent)>,
}

impl MockTerminal {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(MockTerminalState::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, MockTerminalState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn write_text(row: &mut TerminalRow, text: &str, color: TerminalColor) {
    for (index, ch) in text.chars().enumerate() {
        let Some(cell) = row.cells.get_mut(index) else {
            break;
        };
        cell.text = ch.to_string();
        cell.width = 1;
        cell.foreground = color.clone();
    }
}

fn wrap_prompt(columns: u16) -> (Vec<TerminalRow>, u16) {
    let columns = columns.max(1);
    let mut rows = Vec::new();
    let mut row = TerminalRow::empty(columns);
    let mut column = 0usize;
    for (text, color) in [
        ("PS ", TerminalColor::Default),
        (PROMPT_PATH, TerminalColor::Indexed(4)),
        (PROMPT_TAIL, TerminalColor::Default),
    ] {
        for ch in text.chars() {
            if column >= usize::from(columns) {
                rows.push(row);
                row = TerminalRow::empty(columns);
                column = 0;
            }
            let cell = &mut row.cells[column];
            cell.text = ch.to_string();
            cell.width = 1;
            cell.foreground = color.clone();
            column += 1;
        }
    }
    let tail_column = column as u16;
    rows.push(row);
    (rows, tail_column)
}

fn build_snapshot(
    id: TerminalId,
    cwd: &Path,
    columns: u16,
    rows: u16,
    revision: u64,
) -> TerminalSnapshot {
    let columns = columns.max(1);
    let mut banner = TerminalRow::empty(columns);
    write_text(&mut banner, BANNER, TerminalColor::Default);
    let (template, cursor_column) = wrap_prompt(columns);
    let mut screen_rows = Vec::new();
    for _ in 0..PROMPT_LINES {
        screen_rows.extend(template.iter().cloned());
    }
    let content_rows = screen_rows.len();
    let total_rows = rows.max(content_rows as u16).max(1);
    while screen_rows.len() < usize::from(total_rows) {
        screen_rows.push(TerminalRow::empty(columns));
    }
    let cursor_row = content_rows.saturating_sub(1) as u16;
    let screen = TerminalScreen {
        size: TerminalSize::new(columns, total_rows),
        rows: screen_rows,
        cursor: TerminalCursor {
            row: cursor_row,
            column: cursor_column,
            visible: true,
        },
        modes: TerminalModes::default(),
        scrollback: vec![banner],
    };
    TerminalSnapshot {
        id,
        cwd: cwd.to_owned(),
        status: TerminalStatus::Running,
        revision,
        screen,
    }
}

impl TerminalBackend for MockTerminal {
    fn start(&self, cwd: &Path, columns: u16, rows: u16) -> Result<TerminalId, TerminalError> {
        let mut state = self.lock();
        state.next += 1;
        let id = TerminalId::new(format!("terminal-demo-{}", state.next));
        let snapshot = build_snapshot(id.clone(), cwd, columns, rows, 1);
        state.terminals.insert(id.as_str().to_owned(), snapshot);
        Ok(id)
    }

    fn attach(&self, _: &Path, id: &TerminalId) -> Result<TerminalSnapshot, TerminalError> {
        self.lock()
            .terminals
            .get(id.as_str())
            .cloned()
            .ok_or_else(|| TerminalError::new("Terminal が見つかりません"))
    }

    fn input(&self, _: &TerminalId, _: &TerminalInput) -> Result<(), TerminalError> {
        Ok(())
    }

    fn resize(&self, id: &TerminalId, columns: u16, rows: u16) -> Result<(), TerminalError> {
        let mut state = self.lock();
        let Some(current) = state.terminals.get(id.as_str()).cloned() else {
            return Ok(());
        };
        let revision = current.revision.saturating_add(1);
        let snapshot = build_snapshot(id.clone(), &current.cwd, columns, rows, revision);
        state
            .terminals
            .insert(id.as_str().to_owned(), snapshot.clone());
        state
            .pending
            .push((id.clone(), TerminalEvent::Snapshot(snapshot)));
        Ok(())
    }

    fn drain(&self, id: &TerminalId) -> Result<Vec<TerminalEvent>, TerminalError> {
        let mut state = self.lock();
        let mut events = Vec::new();
        let mut remaining = Vec::new();
        for (target, event) in state.pending.drain(..) {
            if target == *id {
                events.push(event);
            } else {
                remaining.push((target, event));
            }
        }
        state.pending = remaining;
        Ok(events)
    }

    fn terminate(&self, id: &TerminalId) -> Result<(), TerminalError> {
        self.lock().terminals.remove(id.as_str());
        Ok(())
    }
}

impl TerminalBackend for PrototypeBackend {
    fn start(&self, cwd: &Path, columns: u16, rows: u16) -> Result<TerminalId, TerminalError> {
        self.terminal.start(cwd, columns, rows)
    }

    fn attach(&self, cwd: &Path, id: &TerminalId) -> Result<TerminalSnapshot, TerminalError> {
        self.terminal.attach(cwd, id)
    }

    fn input(&self, id: &TerminalId, input: &TerminalInput) -> Result<(), TerminalError> {
        self.terminal.input(id, input)
    }

    fn resize(&self, id: &TerminalId, columns: u16, rows: u16) -> Result<(), TerminalError> {
        self.terminal.resize(id, columns, rows)
    }

    fn drain(&self, id: &TerminalId) -> Result<Vec<TerminalEvent>, TerminalError> {
        self.terminal.drain(id)
    }

    fn terminate(&self, id: &TerminalId) -> Result<(), TerminalError> {
        self.terminal.terminate(id)
    }
}
