pub(super) fn keystroke_from_event(keystroke: &gpui::Keystroke) -> Option<String> {
    let key = keystroke.key.to_lowercase();
    if matches!(
        key.as_str(),
        "control" | "ctrl" | "alt" | "shift" | "cmd" | "win" | "super" | "platform"
    ) {
        return None;
    }
    let token = match key.as_str() {
        "escape" | "enter" | "tab" | "backspace" | "delete" | "insert" | "home" | "end"
        | "pageup" | "pagedown" => key.clone(),
        "left" | "arrowleft" => "left".to_owned(),
        "right" | "arrowright" => "right".to_owned(),
        "up" | "arrowup" => "up".to_owned(),
        "down" | "arrowdown" => "down".to_owned(),
        "space" => "space".to_owned(),
        _ if key.len() == 1 => key,
        _ if key.starts_with('f')
            && key.len() >= 2
            && key[1..].chars().all(|c| c.is_ascii_digit()) =>
        {
            key
        }
        _ => {
            let text = keystroke.key_char.as_deref()?;
            if text == " " {
                "space".to_owned()
            } else if text.chars().count() == 1 {
                text.to_lowercase()
            } else {
                return None;
            }
        }
    };
    let mut parts = Vec::new();
    if keystroke.modifiers.control {
        parts.push("ctrl".to_owned());
    }
    if keystroke.modifiers.alt {
        parts.push("alt".to_owned());
    }
    if keystroke.modifiers.shift {
        parts.push("shift".to_owned());
    }
    if keystroke.modifiers.platform {
        parts.push("cmd".to_owned());
    }
    parts.push(token);
    Some(parts.join("-"))
}

pub(super) fn normalize_keystroke(raw: &str) -> String {
    let parts = raw
        .to_lowercase()
        .split('-')
        .map(|part| if part == "meta" { "cmd" } else { part })
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let modifiers = ["ctrl", "alt", "shift", "cmd"]
        .into_iter()
        .filter(|modifier| parts.iter().any(|part| part == modifier))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let keys = parts
        .into_iter()
        .filter(|part| !matches!(part.as_str(), "ctrl" | "alt" | "shift" | "cmd"));
    modifiers
        .into_iter()
        .chain(keys)
        .collect::<Vec<_>>()
        .join("-")
}

pub(super) fn keystroke_label(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    raw.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "ctrl" => "Ctrl".to_owned(),
            "alt" => "Alt".to_owned(),
            "shift" => "Shift".to_owned(),
            "cmd" => "Cmd".to_owned(),
            "enter" => "Enter".to_owned(),
            "escape" => "Escape".to_owned(),
            "space" => "Space".to_owned(),
            "tab" => "Tab".to_owned(),
            "backspace" => "Backspace".to_owned(),
            "delete" => "Delete".to_owned(),
            "insert" => "Insert".to_owned(),
            "left" => "Left".to_owned(),
            "right" => "Right".to_owned(),
            "up" => "Up".to_owned(),
            "down" => "Down".to_owned(),
            "home" => "Home".to_owned(),
            "end" => "End".to_owned(),
            "pageup" => "Page Up".to_owned(),
            "pagedown" => "Page Down".to_owned(),
            _ => part.to_uppercase(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub(super) fn keymap_menu_label(template: &str, key: &str) -> String {
    template.replace("{key}", key)
}
