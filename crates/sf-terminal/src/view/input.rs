use super::TerminalFeature;
use gpui::{
    Bounds, Context, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, Window,
};
use sf_protocol::terminal::{TerminalInput, TerminalKey, TerminalKeyEvent, TerminalModifiers};
use std::{collections::VecDeque, ops::Range, time::Duration};

/// Text 入力をまとめて送る待ち時間。1 frame 程度に収める。
pub(super) const INPUT_BATCH_DELAY: Duration = Duration::from_millis(8);

/// 端末ごとの送信待ち入力。
///
/// Text は flush まで結合して 1 回で送る。Key / Paste は順序の境界として、
/// 先行する Text を同じ batch に含めて即時 flush する。
#[derive(Default)]
pub(super) struct TerminalInputQueue {
    pending: VecDeque<TerminalInput>,
    in_flight: Option<InFlightBatch>,
    /// pending に Key/Paste が含まれ、待ち時間を置かずに送る必要がある。
    immediate: bool,
}

struct InFlightBatch {
    sequence: u64,
    inputs: Vec<TerminalInput>,
}

pub(super) struct InputBatch {
    pub sequence: u64,
    pub inputs: Vec<TerminalInput>,
}

impl TerminalInputQueue {
    pub(super) fn enqueue_text(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        match self.pending.back_mut() {
            Some(TerminalInput::Text(pending)) => pending.push_str(&text),
            _ => self.pending.push_back(TerminalInput::Text(text)),
        }
    }

    /// Key/Paste を、先行する Text を追い越さない境界として積む。
    pub(super) fn enqueue_immediate(&mut self, input: TerminalInput) {
        debug_assert!(matches!(
            input,
            TerminalInput::Key(_) | TerminalInput::Paste(_)
        ));
        self.pending.push_back(input);
        self.immediate = true;
    }

    pub(super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(super) fn has_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    pub(super) fn should_flush_now(&self) -> bool {
        self.immediate && !self.pending.is_empty() && self.in_flight.is_none()
    }

    /// 待ち入力を 1 batch にまとめる。送信中は次の batch を作らない。
    pub(super) fn begin_flush(&mut self, sequence: u64) -> Option<InputBatch> {
        if self.in_flight.is_some() || self.pending.is_empty() {
            return None;
        }
        let mut inputs = Vec::with_capacity(self.pending.len());
        for input in self.pending.drain(..) {
            match (inputs.last_mut(), input) {
                (Some(TerminalInput::Text(previous)), TerminalInput::Text(text)) => {
                    previous.push_str(&text);
                }
                (_, input) => inputs.push(input),
            }
        }
        self.immediate = false;
        self.in_flight = Some(InFlightBatch {
            sequence,
            inputs: inputs.clone(),
        });
        Some(InputBatch { sequence, inputs })
    }

    pub(super) fn succeed(&mut self, sequence: u64) -> bool {
        match self.in_flight.take() {
            Some(in_flight) if in_flight.sequence == sequence => true,
            Some(in_flight) => {
                self.in_flight = Some(in_flight);
                false
            }
            None => false,
        }
    }

    /// 失敗した batch のうち受理済みでない入力を先頭へ戻す。
    ///
    /// `applied` 件は受理済みなので再送しない。受理順序を保つため逆順に積む。
    pub(super) fn fail(&mut self, sequence: u64, applied: usize) -> bool {
        let Some(in_flight) = self.in_flight.take() else {
            return false;
        };
        if in_flight.sequence != sequence {
            self.in_flight = Some(in_flight);
            return false;
        }
        let applied = applied.min(in_flight.inputs.len());
        self.immediate |= in_flight.inputs[applied..]
            .iter()
            .any(|input| !matches!(input, TerminalInput::Text(_)));
        for input in in_flight.inputs.into_iter().skip(applied).rev() {
            self.pending.push_front(input);
        }
        true
    }
}

impl TerminalFeature {
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // モーダル表示中は Terminal へキーを渡さない。文字入力は
        // PanelDialog が focused field の input handler へ届ける。
        if self.dialog.is_some() {
            return;
        }
        let key = &event.keystroke;
        if key.modifiers.control && key.key.eq_ignore_ascii_case("v") {
            self.send_clipboard(cx);
            cx.stop_propagation();
            return;
        }
        if !self.marked.is_empty() {
            return;
        }
        if let Some(event) = semantic_key(key) {
            self.send_input(TerminalInput::Key(event), cx);
            cx.stop_propagation();
        }
    }
}

fn semantic_key(key: &gpui::Keystroke) -> Option<TerminalKeyEvent> {
    let name = key.key.to_ascii_lowercase();
    let terminal_key = match name.as_str() {
        "enter" => TerminalKey::Enter,
        "backspace" => TerminalKey::Backspace,
        "tab" => TerminalKey::Tab,
        "escape" => TerminalKey::Escape,
        "up" => TerminalKey::ArrowUp,
        "down" => TerminalKey::ArrowDown,
        "left" => TerminalKey::ArrowLeft,
        "right" => TerminalKey::ArrowRight,
        "home" => TerminalKey::Home,
        "end" => TerminalKey::End,
        "insert" => TerminalKey::Insert,
        "delete" => TerminalKey::Delete,
        "pageup" => TerminalKey::PageUp,
        "pagedown" => TerminalKey::PageDown,
        "f1" => TerminalKey::Function(1),
        "f2" => TerminalKey::Function(2),
        "f3" => TerminalKey::Function(3),
        "f4" => TerminalKey::Function(4),
        "f5" => TerminalKey::Function(5),
        "f6" => TerminalKey::Function(6),
        "f7" => TerminalKey::Function(7),
        "f8" => TerminalKey::Function(8),
        "f9" => TerminalKey::Function(9),
        "f10" => TerminalKey::Function(10),
        "f11" => TerminalKey::Function(11),
        "f12" => TerminalKey::Function(12),
        _ => {
            // 通常文字とShiftのみの文字はGPUIのtext/IME入力へ渡す。
            if !(key.modifiers.control || key.modifiers.alt || key.modifiers.platform) {
                return None;
            }
            let text = key.key_char.clone().or_else(|| {
                let mut characters = key.key.chars();
                (characters.next().is_some() && characters.next().is_none())
                    .then(|| key.key.clone())
            })?;
            TerminalKey::Character(text)
        }
    };
    Some(TerminalKeyEvent {
        key: terminal_key,
        modifiers: TerminalModifiers {
            shift: key.modifiers.shift,
            control: key.modifiers.control,
            alt: key.modifiers.alt,
            super_key: key.modifiers.platform,
        },
    })
}

include!("input_handler.rs");
