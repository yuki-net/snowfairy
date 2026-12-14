use super::*;

pub fn normalized_size(size: TerminalSize) -> TerminalSize {
    TerminalSize::new(size.columns.max(2), size.rows.max(1))
}

/// scrollbackの差分を内容で計算する。
/// lengthが同じでも内容が変わっているケース（drop + append）を検出する。
/// 安全に差分化できない場合はresetを返す。
///
/// アルゴリズム:
/// 1. 共通prefix（先頭から一致する行）を検出
/// 2. 残りのold suffixとnew suffixを比較
/// 3. 残りのold suffixとnew prefixが一致する部分（重なり）を検出
///
/// 例: old = [A, B, C, D], new = [C, D, E, F]
///   → prefix=0, oldの[C, D] == newの[C, D]（重なり2行）
///   → dropped = 2 (A, B), rows = [E, F]
pub(super) fn compute_scrollback_delta(
    old: &[TerminalRow],
    new: &[TerminalRow],
) -> Option<TerminalScrollbackDelta> {
    if old == new {
        return None;
    }

    let old_len = old.len();
    let new_len = new.len();

    // 両方空なら変更なし
    if old_len == 0 && new_len == 0 {
        return None;
    }

    // 空からあるへ
    if old_len == 0 {
        return Some(TerminalScrollbackDelta {
            reset: false,
            dropped: 0,
            rows: new.to_vec(),
        });
    }
    // あるから空へ
    if new_len == 0 {
        return Some(TerminalScrollbackDelta {
            reset: true,
            dropped: 0,
            rows: Vec::new(),
        });
    }

    // 1. 共通prefixの長さを求める
    let mut prefix = 0;
    let min_len = old_len.min(new_len);
    while prefix < min_len && old[prefix] == new[prefix] {
        prefix += 1;
    }

    // 残りのスライス
    let old_rest = &old[prefix..];
    let new_rest = &new[prefix..];
    let old_rest_len = old_rest.len();
    let new_rest_len = new_rest.len();

    // 共通prefixを残した置換はfront drop + appendでは表現できない。
    // prefixを除いてdroppedを数えるとClientの履歴先頭を誤って削除する。
    if prefix > 0 && old_rest_len > 0 && new_rest_len > 0 {
        return Some(TerminalScrollbackDelta {
            reset: true,
            dropped: 0,
            rows: new.to_vec(),
        });
    }

    // どちらも残りが空 → 変更なし（すでにold==newでNoneを返している）
    if old_rest_len == 0 && new_rest_len == 0 {
        return None;
    }

    // 2. 純粋なappend: oldの残りが空
    if old_rest_len == 0 {
        return Some(TerminalScrollbackDelta {
            reset: false,
            dropped: 0,
            rows: new_rest.to_vec(),
        });
    }

    // 3. newの残りが空 → oldのprefixがnew全体と一致している
    // 2つのケース:
    //   a) 先頭drop: old = [A, B, C], new = [B, C] → prefix=0, dropped=1
    //      newがoldのsuffixと一致するので、droppedは正しい
    //   b) 末尾truncate: old = [A, B, C], new = [A, B] → prefix=2, dropped=1
    //      newがoldのprefixと一致するので、これは末尾truncate
    //      Client側でdrain(..1)すると[B, C]になって誤り→reset
    if new_rest_len == 0 {
        if prefix == 0 {
            // 先頭drop: newはoldのsuffix。droppedはscrollback先頭から削除する行数
            return Some(TerminalScrollbackDelta {
                reset: false,
                dropped: old_rest_len as u16,
                rows: Vec::new(),
            });
        } else {
            // 末尾truncate: newはoldのprefix。incrementalに表現できない→reset
            return Some(TerminalScrollbackDelta {
                reset: true,
                dropped: 0,
                rows: new.to_vec(),
            });
        }
    }

    // 4. drop + append: old_restのsuffixとnew_restのprefixの重なりを検出
    let max_overlap = old_rest_len.min(new_rest_len);
    let mut overlap = 0;
    for candidate in (1..=max_overlap).rev() {
        if old_rest[old_rest_len - candidate..] == new_rest[..candidate] {
            overlap = candidate;
            break;
        }
    }

    let dropped = old_rest_len - overlap;
    let appended_rows = new_rest[overlap..].to_vec();

    Some(TerminalScrollbackDelta {
        reset: false,
        dropped: dropped as u16,
        rows: appended_rows,
    })
}

pub(super) fn engine_size(size: TerminalSize) -> wezterm_term::TerminalSize {
    wezterm_term::TerminalSize {
        rows: size.rows as usize,
        cols: size.columns as usize,
        ..Default::default()
    }
}

pub(super) fn key_code(key: &TerminalKey) -> Result<KeyCode, TerminalError> {
    Ok(match key {
        TerminalKey::Character(text) => {
            let mut chars = text.chars();
            let character = chars
                .next()
                .ok_or_else(|| TerminalError::new("empty terminal key"))?;
            if chars.next().is_some() {
                return Err(TerminalError::new(
                    "terminal key must be one character; use Text for committed text",
                ));
            }
            KeyCode::Char(character)
        }
        TerminalKey::Enter => KeyCode::Enter,
        TerminalKey::Backspace => KeyCode::Backspace,
        TerminalKey::Tab => KeyCode::Tab,
        TerminalKey::Escape => KeyCode::Escape,
        TerminalKey::ArrowUp => KeyCode::UpArrow,
        TerminalKey::ArrowDown => KeyCode::DownArrow,
        TerminalKey::ArrowLeft => KeyCode::LeftArrow,
        TerminalKey::ArrowRight => KeyCode::RightArrow,
        TerminalKey::Home => KeyCode::Home,
        TerminalKey::End => KeyCode::End,
        TerminalKey::Insert => KeyCode::Insert,
        TerminalKey::Delete => KeyCode::Delete,
        TerminalKey::PageUp => KeyCode::PageUp,
        TerminalKey::PageDown => KeyCode::PageDown,
        TerminalKey::Function(number @ 1..=12) => KeyCode::Function(*number),
        TerminalKey::Function(_) => {
            return Err(TerminalError::new("unsupported terminal function key"));
        }
    })
}

pub(super) fn key_modifiers(modifiers: TerminalModifiers) -> KeyModifiers {
    let mut result = KeyModifiers::NONE;
    result.set(KeyModifiers::CTRL, modifiers.control);
    result.set(KeyModifiers::ALT, modifiers.alt);
    result.set(KeyModifiers::SHIFT, modifiers.shift);
    result.set(KeyModifiers::SUPER, modifiers.super_key);
    result
}

pub(super) fn row_from_engine(line: &Line, columns: u16) -> TerminalRow {
    let mut row = TerminalRow::empty(columns);
    row.wrapped = line.last_cell_was_wrapped();
    for cell in line.visible_cells() {
        let column = cell.cell_index();
        if column >= columns as usize {
            break;
        }
        let width = cell.width().min(columns as usize - column).max(1);
        let attrs = cell.attrs();
        row.cells[column] = TerminalCell {
            text: cell.str().to_owned(),
            width: width as u8,
            foreground: color_from_engine(attrs.foreground()),
            background: color_from_engine(attrs.background()),
            bold: attrs.intensity() == Intensity::Bold,
            italic: attrs.italic(),
            underline: attrs.underline() != Underline::None,
            dim: attrs.intensity() == Intensity::Half,
            inverse: attrs.reverse(),
        };
        for spacer in &mut row.cells[column + 1..column + width] {
            spacer.text.clear();
            spacer.width = 0;
        }
    }
    row
}

pub(super) fn color_from_engine(color: ColorAttribute) -> TerminalColor {
    match color {
        ColorAttribute::Default => TerminalColor::Default,
        ColorAttribute::PaletteIndex(index) => TerminalColor::Indexed(index),
        ColorAttribute::TrueColorWithPaletteFallback(rgb, _)
        | ColorAttribute::TrueColorWithDefaultFallback(rgb) => {
            let (red, green, blue, _) = rgb.to_srgb_u8();
            TerminalColor::Rgb { red, green, blue }
        }
    }
}
