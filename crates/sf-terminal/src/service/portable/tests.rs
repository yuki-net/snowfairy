use super::*;
use sf_protocol::terminal::TerminalKeyEvent;

#[test]
fn encodes_keys_and_paste_using_terminal_modes() {
    let mut renderer = Renderer::new(TerminalSize::new(80, 24)).unwrap();
    let key = |key, modifiers| TerminalInput::Key(TerminalKeyEvent { key, modifiers });
    let control = TerminalModifiers {
        control: true,
        ..Default::default()
    };
    let alt = TerminalModifiers {
        alt: true,
        ..Default::default()
    };
    let shift = TerminalModifiers {
        shift: true,
        ..Default::default()
    };
    assert_eq!(
        renderer
            .input(&key(TerminalKey::Character("c".into()), control))
            .unwrap(),
        b"\x03"
    );
    assert_eq!(
        renderer.input(&key(TerminalKey::Backspace, alt)).unwrap(),
        b"\x1b\x7f"
    );
    assert_eq!(
        renderer.input(&key(TerminalKey::Tab, shift)).unwrap(),
        b"\x1b[Z"
    );
    assert_eq!(
        renderer.input(&key(TerminalKey::ArrowUp, control)).unwrap(),
        b"\x1b[1;5A"
    );
    assert_eq!(
        renderer
            .input(&key(TerminalKey::Function(5), control))
            .unwrap(),
        b"\x1b[15;5~"
    );
    assert_eq!(
        renderer
            .input(&TerminalInput::Text("日本語".into()))
            .unwrap(),
        "日本語".as_bytes()
    );
    renderer.process(b"\x1b[?1h\x1b[?2004h");
    assert_eq!(
        renderer
            .input(&key(TerminalKey::Home, Default::default()))
            .unwrap(),
        b"\x1bOH"
    );
    assert_eq!(
        renderer
            .input(&TerminalInput::Paste("paste\x1b[201~".into()))
            .unwrap(),
        b"\x1b[200~paste\x1b[201~"
    );
    assert!(
        renderer
            .input(&key(
                TerminalKey::Character("ab".into()),
                Default::default()
            ))
            .is_err()
    );
}

#[test]
fn paste_newlines_follow_pty_type() {
    let input = TerminalInput::Paste("a\nb\rc\r\nd".into());
    let posix = Renderer::with_conpty(TerminalSize::new(80, 24), false).unwrap();
    let windows = Renderer::with_conpty(TerminalSize::new(80, 24), true).unwrap();
    assert_eq!(posix.input(&input).unwrap(), b"a\rb\rc\rd");
    assert_eq!(windows.input(&input).unwrap(), b"a\r\nb\r\nc\r\nd");
}

#[test]
fn renders_styles_wide_characters_modes_and_split_escape_sequences() {
    let mut renderer = Renderer::new(TerminalSize::new(12, 3)).unwrap();
    assert!(renderer.process(b"hello \x1b[31").is_empty());
    assert!(renderer.process("m猫\x1b[?2004h".as_bytes()).is_empty());
    let screen = renderer.snapshot();
    assert!(screen.plain_text().contains("hello 猫"));
    assert_eq!(
        screen.rows[0].cells[6].foreground,
        TerminalColor::Indexed(1)
    );
    assert_eq!(screen.rows[0].cells[6].width, 2);
    assert_eq!(screen.rows[0].cells[7].width, 0);
    assert!(screen.rows[0].cells[7].text.is_empty());
    assert!(screen.modes.bracketed_paste);
}

#[test]
fn replies_to_cursor_queries_and_preserves_scrollback() {
    let mut renderer = Renderer::new(TerminalSize::new(8, 2)).unwrap();
    assert_eq!(renderer.process(b"abc\x1b[6n"), b"\x1b[1;4R");
    renderer.process(b"\r\nline2\r\nline3");
    let screen = renderer.snapshot();
    assert!(
        screen
            .scrollback
            .iter()
            .any(|row| row.plain_text().contains("abc"))
    );
    assert!(screen.plain_text().contains("line3"));
    renderer.resize(TerminalSize::new(10, 3)).unwrap();
    assert_eq!(renderer.snapshot().size, TerminalSize::new(10, 3));
}
