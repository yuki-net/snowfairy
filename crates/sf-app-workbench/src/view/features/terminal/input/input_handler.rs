use super::*;

impl EntityInputHandler for TerminalFeature {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let utf16 = self.marked.encode_utf16().collect::<Vec<_>>();
        let range = range.start.min(utf16.len())..range.end.min(utf16.len());
        actual.replace(range.clone());
        Some(String::from_utf16_lossy(&utf16[range]))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.marked.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.marked.is_empty()).then(|| 0..self.marked.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked.clear();
        self.send_text(text.to_owned(), cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked = text.to_owned();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // 変換候補ウィンドウをカーソル付近へ出すため、ターミナル全体ではなくカーソルセルを返す。
        self.cursor_cell_bounds(bounds.origin)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: TerminalKey, control: bool) -> TerminalInput {
        TerminalInput::Key(TerminalKeyEvent {
            key,
            modifiers: TerminalModifiers {
                control,
                ..Default::default()
            },
        })
    }

    #[test]
    fn text_is_batched_until_flush_without_loss() {
        let mut queue = TerminalInputQueue::default();
        queue.enqueue_text("a".into());
        queue.enqueue_text("bc".into());
        assert!(!queue.should_flush_now());

        let batch = queue.begin_flush(1).expect("pending text is flushed");
        assert_eq!(batch.inputs, vec![TerminalInput::Text("abc".into())]);
        assert!(queue.begin_flush(2).is_none());
        assert!(queue.succeed(1));
        assert!(!queue.has_pending());
        assert!(!queue.has_in_flight());
    }

    #[test]
    fn text_key_and_paste_keep_their_order_across_flushes() {
        let mut queue = TerminalInputQueue::default();
        queue.enqueue_text("ab".into());
        queue.enqueue_immediate(key(TerminalKey::Enter, false));

        let first = queue.begin_flush(1).expect("key flushes pending text");
        assert_eq!(
            first.inputs,
            vec![
                TerminalInput::Text("ab".into()),
                key(TerminalKey::Enter, false)
            ]
        );

        // 送信中に届いた入力は次の batch へ回り、先行 batch を追い越さない。
        queue.enqueue_text("cd".into());
        queue.enqueue_immediate(TerminalInput::Paste("paste".into()));
        assert!(queue.begin_flush(2).is_none());
        assert!(queue.succeed(1));

        let second = queue.begin_flush(2).expect("queued input keeps order");
        assert_eq!(
            second.inputs,
            vec![
                TerminalInput::Text("cd".into()),
                TerminalInput::Paste("paste".into())
            ]
        );
    }

    #[test]
    fn control_key_is_flushed_immediately_before_pending_text() {
        let mut queue = TerminalInputQueue::default();
        queue.enqueue_text("sleep 1".into());
        assert!(!queue.should_flush_now());

        queue.enqueue_immediate(key(TerminalKey::Character("c".into()), true));
        assert!(queue.should_flush_now());
        let batch = queue.begin_flush(1).expect("control key is not delayed");
        assert_eq!(
            batch.inputs,
            vec![
                TerminalInput::Text("sleep 1".into()),
                key(TerminalKey::Character("c".into()), true)
            ]
        );
    }

    #[test]
    fn failed_batch_requeues_only_unapplied_inputs() {
        let mut queue = TerminalInputQueue::default();
        queue.enqueue_text("ab".into());
        queue.enqueue_immediate(key(TerminalKey::Character("c".into()), true));
        queue.enqueue_immediate(TerminalInput::Paste("paste".into()));

        let _first = queue.begin_flush(7).expect("first batch");
        assert!(queue.fail(7, 1));
        let retry = queue.begin_flush(8).expect("unapplied inputs are retried");
        assert_eq!(
            retry.inputs,
            vec![
                key(TerminalKey::Character("c".into()), true),
                TerminalInput::Paste("paste".into())
            ],
            "applied text must not be sent twice"
        );

        // 再試行も先頭で失敗しても、受理済み件数より後だけを保持する。
        assert!(queue.fail(8, 0));
        let again = queue.begin_flush(9).expect("failed inputs stay queued");
        assert_eq!(again.inputs, retry.inputs);

        assert!(queue.fail(9, 2));
        assert!(!queue.has_pending(), "applied inputs are complete");
    }

    #[test]
    fn stale_batch_result_does_not_consume_the_current_flush() {
        let mut queue = TerminalInputQueue::default();
        queue.enqueue_text("old".into());
        let old = queue.begin_flush(1).unwrap();
        assert!(queue.succeed(1));
        queue.enqueue_text("new".into());
        let current = queue.begin_flush(2).unwrap();

        assert!(!queue.fail(1, 0));
        assert!(!queue.succeed(old.sequence));
        assert!(queue.succeed(current.sequence));
        assert!(!queue.has_pending());
    }

    #[test]
    fn printable_keys_remain_on_the_gpui_text_and_ime_path() {
        for text in ["a", "A", " ", "あ"] {
            for shift in [false, true] {
                let mut key = gpui::Keystroke {
                    key: text.to_owned(),
                    key_char: Some(text.to_owned()),
                    ..Default::default()
                };
                key.modifiers.shift = shift;
                assert_eq!(semantic_key(&key), None);
            }
        }
    }

    #[test]
    fn terminal_keys_are_sent_as_semantic_events() {
        let mut key = gpui::Keystroke {
            key: "c".to_owned(),
            ..Default::default()
        };
        key.modifiers.control = true;
        assert_eq!(
            semantic_key(&key),
            Some(TerminalKeyEvent {
                key: TerminalKey::Character("c".to_owned()),
                modifiers: TerminalModifiers {
                    control: true,
                    ..Default::default()
                },
            })
        );
        key.modifiers.control = false;
        key.key = "up".to_owned();
        assert_eq!(
            semantic_key(&key).map(|event| event.key),
            Some(TerminalKey::ArrowUp)
        );
        key.key = "tab".to_owned();
        key.modifiers.shift = true;
        assert_eq!(
            semantic_key(&key).map(|event| event.modifiers.shift),
            Some(true)
        );
    }

    #[test]
    fn terminal_ctrl_space_keeps_the_character_and_modifier_meaning() {
        let mut key = gpui::Keystroke {
            key: "space".to_owned(),
            key_char: Some(" ".to_owned()),
            ..Default::default()
        };
        key.modifiers.control = true;
        assert_eq!(
            semantic_key(&key),
            Some(TerminalKeyEvent {
                key: TerminalKey::Character(" ".to_owned()),
                modifiers: TerminalModifiers {
                    control: true,
                    ..Default::default()
                },
            })
        );
    }
}
