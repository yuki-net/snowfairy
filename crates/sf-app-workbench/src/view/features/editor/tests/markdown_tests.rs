use super::*;
use crate::view::features::editor::MarkdownViewMode;
use gpui::{Modifiers, MouseButton, point, px, size};
use sf_protocol::document::{Document, Encoding};
use sf_ui_kit::theme;
use std::path::PathBuf;

fn draw(visual: &mut gpui::VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

#[gpui::test]
fn ending_split_view_clears_dragging_so_reopened_split_does_not_resize(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let document_id = DocumentId::new("markdown-split-drag");
    let (editor, visual) = cx.add_window_view(|_, cx| {
        let port = sf_editor::client_adapter::fixture::Fixture::default();
        let worker = ClientWorker::new(port.client());
        let mut editor = Editor::new_with_initial_snapshot(worker, false, cx);
        editor.session = Document::draft(
            PathBuf::from("note.md"),
            "# Title\n\nbody text".into(),
            Encoding::Utf8,
        );
        editor.document_id = Some(document_id.clone());
        editor
            .markdown_modes
            .insert(document_id.clone(), MarkdownViewMode::Split);
        editor
    });
    visual.simulate_resize(size(px(800.0), px(600.0)));
    draw(visual);

    let handle = visual
        .debug_bounds("markdown-split-handle")
        .expect("split handle is visible");
    let start = handle.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(visual);
    assert!(editor.read_with(visual, |editor, _| { editor.markdown_split_dragging.get() }));

    editor.update(visual, |editor, cx| editor.toggle_markdown_split(cx));
    draw(visual);
    assert!(!editor.read_with(visual, |editor, _| { editor.markdown_split_dragging.get() }));
    visual.simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
    draw(visual);

    editor.update(visual, |editor, cx| editor.toggle_markdown_split(cx));
    draw(visual);
    let ratio = editor.read_with(visual, |editor, _| editor.markdown_split_ratio);
    visual.simulate_mouse_move(
        point(px(620.0), px(80.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(visual);
    let after = editor.read_with(visual, |editor, _| editor.markdown_split_ratio);
    assert_eq!(after, ratio);
}
