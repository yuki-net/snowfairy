use sf_app_core::client_state::ResolvedSettings;

pub(super) fn terminal_font_family(values: &ResolvedSettings) -> Option<String> {
    values
        .terminal_font_family()
        .filter(|value| !value.is_empty())
}

pub(super) fn terminal_font_size(values: &ResolvedSettings) -> Option<u8> {
    values.terminal_font_size().filter(|value| *value > 0)
}

pub(super) fn terminal_line_height_percent(values: &ResolvedSettings) -> Option<u8> {
    values
        .terminal_line_height_percent()
        .filter(|value| *value > 0)
}

pub(super) fn terminal_caret(
    values: &ResolvedSettings,
) -> Option<sf_protocol::settings::TerminalCaretShape> {
    values.terminal_caret_shape()
}

pub(super) fn terminal_profile(values: &ResolvedSettings) -> Option<String> {
    values
        .terminal_default_profile()
        .filter(|value| !value.is_empty())
}
