use super::*;

#[test]
fn default_bindings_match_previous_gpui_bindings() {
    let expected = [
        KeyBinding::new("backspace", Backspace, Some("Editor")),
        KeyBinding::new("delete", Delete, Some("Editor")),
        KeyBinding::new("left", Left, Some("Editor")),
        KeyBinding::new("right", Right, Some("Editor")),
        KeyBinding::new("shift-left", SelectLeft, Some("Editor")),
        KeyBinding::new("shift-right", SelectRight, Some("Editor")),
        KeyBinding::new("cmd-a", SelectAll, Some("Editor")),
        KeyBinding::new("ctrl-a", SelectAll, Some("Editor")),
        KeyBinding::new("cmd-v", Paste, Some("Editor")),
        KeyBinding::new("ctrl-v", Paste, Some("Editor")),
        KeyBinding::new("cmd-c", Copy, Some("Editor")),
        KeyBinding::new("ctrl-c", Copy, Some("Editor")),
        KeyBinding::new("cmd-x", Cut, Some("Editor")),
        KeyBinding::new("ctrl-x", Cut, Some("Editor")),
        KeyBinding::new("home", Home, Some("Editor")),
        KeyBinding::new("end", End, Some("Editor")),
        KeyBinding::new("enter", Enter, Some("Editor")),
        KeyBinding::new("cmd-o", Open, None),
        KeyBinding::new("ctrl-o", Open, Some("!Terminal")),
        KeyBinding::new("cmd-s", Save, None),
        KeyBinding::new("ctrl-s", Save, Some("!Terminal")),
        KeyBinding::new("ctrl-shift-s", SaveAs, Some("!Terminal")),
        KeyBinding::new("cmd-n", New, None),
        KeyBinding::new("ctrl-n", New, Some("!Terminal")),
        KeyBinding::new("cmd-z", Undo, Some("Editor")),
        KeyBinding::new("ctrl-z", Undo, Some("Editor")),
        KeyBinding::new("cmd-shift-z", Redo, Some("Editor")),
        KeyBinding::new("ctrl-y", Redo, Some("Editor")),
        KeyBinding::new("cmd-f", Find, Some("Editor")),
        KeyBinding::new("ctrl-f", Find, Some("Editor")),
        KeyBinding::new("cmd-g", FindNext, Some("Editor")),
        KeyBinding::new("f3", FindNext, Some("Editor")),
        KeyBinding::new("cmd-shift-k", ShowCommands, None),
        KeyBinding::new("ctrl-shift-k", ShowCommands, Some("!Terminal")),
        KeyBinding::new("backspace", SearchBackspace, Some("QuickSearch")),
        KeyBinding::new("delete", SearchDelete, Some("QuickSearch")),
        KeyBinding::new("left", SearchLeft, Some("QuickSearch")),
        KeyBinding::new("right", SearchRight, Some("QuickSearch")),
        KeyBinding::new("cmd-a", SearchSelectAll, Some("QuickSearch")),
        KeyBinding::new("ctrl-a", SearchSelectAll, Some("QuickSearch")),
        KeyBinding::new("home", SearchHome, Some("QuickSearch")),
        KeyBinding::new("end", SearchEnd, Some("QuickSearch")),
        KeyBinding::new("up", SearchPrevious, Some("QuickSearch")),
        KeyBinding::new("down", SearchNext, Some("QuickSearch")),
        KeyBinding::new("enter", SearchConfirm, Some("QuickSearch")),
        KeyBinding::new("escape", SearchDismiss, Some("QuickSearch")),
        KeyBinding::new("escape", Dismiss, Some("!Terminal")),
        KeyBinding::new("ctrl-j", ToggleBottomZone, Some("!Terminal")),
        KeyBinding::new("ctrl-alt-l", ToggleLeftZone, Some("!Terminal")),
        KeyBinding::new("ctrl-alt-r", ToggleRightZone, Some("!Terminal")),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-q", Quit, Some("!Terminal")),
    ];
    let actual = resolved_bindings(&crate::view::keymap::KeymapRegistry::bundled()).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        assert_eq!(actual.keystrokes(), expected.keystrokes());
        assert!(actual.action().partial_eq(expected.action()));
        assert_eq!(
            actual.predicate().map(|v| v.to_string()),
            expected.predicate().map(|v| v.to_string())
        );
    }
}
