impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        self.session.slice_chars(range).ok()
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_input(range_utf16, new_text, input::EditorInputKind::Commit, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_input(
            range_utf16,
            new_text,
            input::EditorInputKind::Mark(new_selected_range_utf16),
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let position = self.session.char_to_position(range.start).ok()?;
        let layout = self
            .last_line_layouts
            .iter()
            .find(|layout| layout.line_index == position.line as usize)?;
        let local_char = range.start.saturating_sub(layout.start_char);
        let byte = byte_for_char(&layout.line.text, local_char);
        let x = layout.line.x_for_index(byte);
        Some(Bounds::new(
            point(layout.origin.x + x, layout.origin.y),
            size(px(2.0), px(24.0)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.offset_to_utf16(self.index_for_mouse_position(point)))
    }
}

impl Editor {
    fn apply_input(
        &mut self,
        explicit: Option<Range<usize>>,
        text: &str,
        kind: input::EditorInputKind,
        cx: &mut Context<Self>,
    ) {
        if !self.enabled || self.document_id.is_none() || self.is_read_only() {
            return;
        }
        let result = input::InputEdit::new(
            &self.session,
            &self.selected_range,
            self.marked_range.as_ref(),
            explicit,
            text,
            kind,
        )
        .and_then(|plan| {
            self.edit(plan.target.clone(), text, cx)?;
            Ok(plan)
        });
        match result {
            Ok(plan) => {
                self.selected_range = plan.selection;
                self.marked_range = plan.marked;
                self.selection_reversed = false;
            }
            Err(error) => {
                self.status = error.to_string();
            }
        }
        cx.notify();
    }
}
