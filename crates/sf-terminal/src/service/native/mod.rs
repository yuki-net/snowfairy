use std::{
    io::{self, Write},
    sync::{Arc, mpsc},
};

use sf_protocol::terminal::{
    MAX_SCROLLBACK_LINES, TerminalCell, TerminalColor, TerminalCursor, TerminalDelta,
    TerminalError, TerminalInput, TerminalKey, TerminalModes, TerminalModifiers, TerminalRevision,
    TerminalRow, TerminalRowUpdate, TerminalScreen, TerminalScrollbackDelta, TerminalSize,
};
use wezterm_surface::CursorVisibility;
use wezterm_term::{
    Intensity, KeyCode, KeyModifiers, Line, Terminal, TerminalConfiguration, Underline,
    color::{ColorAttribute, ColorPalette},
};

mod convert;
pub use convert::normalized_size;
use convert::*;

#[derive(Debug)]
struct Config;

impl TerminalConfiguration for Config {
    fn color_palette(&self) -> ColorPalette {
        ColorPalette::default()
    }
    fn scrollback_size(&self) -> usize {
        2_000
    }
    fn enable_kitty_keyboard(&self) -> bool {
        true
    }
}

// WezTermのwriter threadで発生した失敗を、画面Deltaとは独立してHostへ通知する。
struct PtyWriter {
    inner: Box<dyn Write + Send>,
    failures: mpsc::Sender<String>,
}

impl Write for PtyWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        // upstreamのThreadedWriterはwriteを一度だけ呼ぶため、ここで全byteを保証する。
        match self.inner.write_all(data) {
            Ok(()) => Ok(data.len()),
            Err(error) => {
                let _ = self.failures.send(error.to_string());
                Err(error)
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush().inspect_err(|error| {
            let _ = self.failures.send(error.to_string());
        })
    }
}

pub struct TerminalEngine {
    term: Terminal,
    failures: mpsc::Receiver<String>,
    size: TerminalSize,
    revision: TerminalRevision,
    last_screen: TerminalScreen,
}

impl TerminalEngine {
    pub fn new(size: TerminalSize, writer: Box<dyn Write + Send>) -> Self {
        Self::with_conpty_quirks(size, writer, cfg!(windows))
    }

    /// PTY が動く Host の種類を指定する。描画する Client の OS とは限らない。
    pub fn with_conpty_quirks(
        size: TerminalSize,
        writer: Box<dyn Write + Send>,
        conpty_quirks: bool,
    ) -> Self {
        let size = normalized_size(size);
        let (sender, failures) = mpsc::channel();
        let term = Terminal::new(
            engine_size(size),
            Arc::new(Config),
            "Snowfairy",
            env!("CARGO_PKG_VERSION"),
            Box::new(PtyWriter {
                inner: writer,
                failures: sender,
            }),
        );
        let term = if conpty_quirks {
            let mut term = term;
            term.enable_conpty_quirks();
            term
        } else {
            term
        };
        let mut engine = Self {
            term,
            failures,
            size,
            revision: 0,
            last_screen: TerminalScreen::empty(size),
        };
        engine.last_screen = engine.screen();
        engine
    }

    pub fn process(&mut self, data: &[u8]) -> TerminalDelta {
        self.term.advance_bytes(data);
        self.revision += 1;
        let screen = self.screen();

        // scrollbackの差分を内容で計算（length比較だけでは不十分）
        let scrollback_delta =
            compute_scrollback_delta(&self.last_screen.scrollback, &screen.scrollback);

        let delta = TerminalDelta {
            revision: self.revision,
            size: self.size,
            changed_rows: screen
                .rows
                .iter()
                .enumerate()
                .filter(|&(row, value)| self.last_screen.rows.get(row) != Some(value))
                .map(|(row, value)| TerminalRowUpdate {
                    row: row as u16,
                    value: value.clone(),
                })
                .collect(),
            cursor: screen.cursor,
            modes: screen.modes,
            scrollback: scrollback_delta,
        };
        self.last_screen = screen;
        delta
    }

    /// 画面サイズを変更し、差分だけを返す。呼出側が画面全体を必要とする場合は
    /// [`Self::snapshot`] を読む。
    pub fn resize(&mut self, size: TerminalSize) -> TerminalDelta {
        let size = normalized_size(size);
        if self.size == size {
            // 同じサイズでは画面を作り直さない。差分も無い。
            return TerminalDelta {
                revision: self.revision,
                size: self.size,
                changed_rows: Vec::new(),
                cursor: self.last_screen.cursor,
                modes: self.last_screen.modes,
                scrollback: None,
            };
        }
        self.size = size;
        self.term.resize(engine_size(self.size));
        self.revision += 1;
        let screen = self.screen();

        // resize時はscrollbackをresetとして再送信
        let scrollback_delta = if !screen.scrollback.is_empty() {
            Some(TerminalScrollbackDelta {
                reset: true,
                dropped: 0,
                rows: screen.scrollback.clone(),
            })
        } else {
            None
        };

        let delta = TerminalDelta {
            revision: self.revision,
            size: self.size,
            changed_rows: screen
                .rows
                .iter()
                .enumerate()
                .map(|(row, value)| TerminalRowUpdate {
                    row: row as u16,
                    value: value.clone(),
                })
                .collect(),
            cursor: screen.cursor,
            modes: screen.modes,
            scrollback: scrollback_delta,
        };
        // delta の組み立てが終わったら、screen をそのまま保持する。全体複製はしない。
        self.last_screen = screen;
        delta
    }

    pub fn input(&mut self, input: &TerminalInput) -> Result<(), TerminalError> {
        let result = match input {
            TerminalInput::Text(text) => text.chars().try_for_each(|character| {
                self.term
                    .key_down(KeyCode::Char(character), KeyModifiers::NONE)
            }),
            TerminalInput::Paste(text) => self.term.send_paste(text),
            TerminalInput::Key(event) => self
                .term
                .key_down(key_code(&event.key)?, key_modifiers(event.modifiers)),
        };
        result.map_err(|error| TerminalError::new(error.to_string()))
    }

    pub fn take_failures(&self) -> impl Iterator<Item = String> + '_ {
        self.failures.try_iter()
    }

    /// 最後に処理した出力を反映した画面。
    pub fn snapshot(&self) -> &TerminalScreen {
        &self.last_screen
    }

    fn screen(&self) -> TerminalScreen {
        let screen = self.term.screen();
        let total_rows = screen.scrollback_rows();
        let columns = self.size.columns;

        // visible行の開始位置を計算
        let visible_start = total_rows.saturating_sub(self.size.rows as usize);

        // scrollback行を取得（visible行を除外し、MAX_SCROLLBACK_LINESで制限）
        // WezTermのscrollback_rows()はvisible rowsを含むため、visible_startまでをscrollbackとする
        let scrollback_start = visible_start.saturating_sub(MAX_SCROLLBACK_LINES);

        // `Screen::with_phys_lines` は VecDeque が 2 スライスに分かれたとき
        // 後半を絶対 index で参照するため範囲外 panic を起こす。
        // `for_each_phys_line` は単一イテレータで走査するので分割形状に依存しない。
        let mut rows = Vec::with_capacity(self.size.rows as usize);
        let mut scrollback = Vec::with_capacity(visible_start - scrollback_start);
        screen.for_each_phys_line(|index, line| {
            let row = || row_from_engine(line, columns);
            if index < scrollback_start {
                return;
            }
            if index < visible_start {
                scrollback.push(row());
            } else {
                rows.push(row());
            }
        });

        let cursor = self.term.cursor_pos();
        TerminalScreen {
            size: self.size,
            rows,
            cursor: TerminalCursor {
                row: cursor.y.clamp(0, self.size.rows.saturating_sub(1) as i64) as u16,
                column: cursor.x.min(self.size.columns.saturating_sub(1) as usize) as u16,
                visible: cursor.visibility == CursorVisibility::Visible,
            },
            modes: TerminalModes {
                application_cursor: self.term.application_cursor_keys_enabled(),
                application_keypad: self.term.application_keypad_enabled(),
                bracketed_paste: self.term.bracketed_paste_enabled(),
                alternate_screen: self.term.is_alt_screen_active(),
            },
            scrollback,
        }
    }
}

#[cfg(test)]
mod tests;
