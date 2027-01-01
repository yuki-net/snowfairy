use super::inline::parse_inline;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Code(String),
    Strong(String),
    Link { text: String, href: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownBlock {
    Heading {
        level: usize,
        text: String,
    },
    Paragraph {
        inline: Vec<Inline>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Inline>>,
    },
    Code {
        lang: String,
        lines: Vec<String>,
    },
    Quote {
        inline: Vec<Inline>,
    },
    Table {
        align: Vec<TableAlign>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn fence_lang(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("```")?;
    let lang = rest.trim();
    if lang
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(lang.to_owned())
    } else {
        None
    }
}

fn heading(line: &str) -> Option<(usize, String)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &line[hashes..];
    let trimmed = rest.trim_start();
    if trimmed.len() == rest.len() || trimmed.is_empty() {
        return None;
    }
    Some((hashes, trimmed.trim().to_owned()))
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    let mut chars = trimmed.chars();
    let Some(marker) = chars.next() else {
        return false;
    };
    if !matches!(marker, '-' | '*' | '_') {
        return false;
    }
    let count = trimmed.chars().filter(|c| *c == marker).count();
    count >= 3 && chars.all(|c| c == marker)
}

fn list_item(line: &str) -> Option<(bool, String)> {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        return Some((false, rest.trim().to_owned()));
    }
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &trimmed[digits..];
        if let Some(item) = rest.strip_prefix(". ") {
            return Some((true, item.trim().to_owned()));
        }
    }
    None
}

fn split_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let trimmed = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let trimmed = trimmed.strip_suffix('|').unwrap_or(trimmed);
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            current.push('|');
            chars.next();
            continue;
        }
        if ch == '|' {
            cells.push(current.trim().to_owned());
            current.clear();
            continue;
        }
        current.push(ch);
    }
    cells.push(current.trim().to_owned());
    cells
}

fn table_align(cell: &str) -> TableAlign {
    let left = cell.starts_with(':');
    let right = cell.ends_with(':');
    if left && right {
        TableAlign::Center
    } else if right {
        TableAlign::Right
    } else {
        TableAlign::Left
    }
}

fn is_table_separator(cell: &str) -> bool {
    let cell = cell.strip_prefix(':').unwrap_or(cell);
    let cell = cell.strip_suffix(':').unwrap_or(cell);
    cell.len() >= 3 && cell.chars().all(|c| c == '-')
}

fn is_table_start(lines: &[String], start: usize) -> bool {
    if start + 1 >= lines.len() || !lines[start].contains('|') {
        return false;
    }
    let header = split_table_row(&lines[start]);
    let separator = split_table_row(&lines[start + 1]);
    !header.is_empty()
        && separator.len() == header.len()
        && separator.iter().all(|cell| is_table_separator(cell))
}

fn starts_block(line: &str) -> bool {
    fence_lang(line).is_some()
        || heading(line).is_some()
        || is_rule(line)
        || list_item(line).is_some()
        || line.starts_with('>')
}

struct ReadResult {
    block: MarkdownBlock,
    next: usize,
}

fn read_code(lines: &[String], start: usize) -> Option<ReadResult> {
    let lang = fence_lang(&lines[start])?;
    let mut body = Vec::new();
    let mut index = start + 1;
    while index < lines.len() && fence_lang(&lines[index]).is_none() {
        body.push(lines[index].clone());
        index += 1;
    }
    let next = if index < lines.len() {
        index + 1
    } else {
        index
    };
    Some(ReadResult {
        block: MarkdownBlock::Code { lang, lines: body },
        next,
    })
}

fn read_heading(lines: &[String], start: usize) -> Option<ReadResult> {
    let (level, text) = heading(&lines[start])?;
    Some(ReadResult {
        block: MarkdownBlock::Heading { level, text },
        next: start + 1,
    })
}

fn read_rule(lines: &[String], start: usize) -> Option<ReadResult> {
    is_rule(&lines[start]).then_some(ReadResult {
        block: MarkdownBlock::Rule,
        next: start + 1,
    })
}

fn read_table(lines: &[String], start: usize) -> Option<ReadResult> {
    if !is_table_start(lines, start) {
        return None;
    }
    let header_cells = split_table_row(&lines[start]);
    let align = split_table_row(&lines[start + 1])
        .iter()
        .map(|cell| table_align(cell))
        .collect();
    let header = header_cells
        .iter()
        .map(|cell| parse_inline(cell))
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    let mut index = start + 2;
    while index < lines.len() && !is_blank(&lines[index]) && lines[index].contains('|') {
        let cells = split_table_row(&lines[index]);
        rows.push(
            (0..header_cells.len())
                .map(|column| parse_inline(cells.get(column).map(String::as_str).unwrap_or("")))
                .collect(),
        );
        index += 1;
    }
    Some(ReadResult {
        block: MarkdownBlock::Table {
            align,
            header,
            rows,
        },
        next: index,
    })
}

fn read_list(lines: &[String], start: usize) -> Option<ReadResult> {
    let (ordered, _) = list_item(&lines[start])?;
    let mut items = Vec::new();
    let mut index = start;
    while index < lines.len() {
        let Some((item_ordered, text)) = list_item(&lines[index]) else {
            break;
        };
        if item_ordered != ordered {
            break;
        }
        items.push(parse_inline(&text));
        index += 1;
    }
    (!items.is_empty()).then_some(ReadResult {
        block: MarkdownBlock::List { ordered, items },
        next: index,
    })
}

fn read_quote(lines: &[String], start: usize) -> Option<ReadResult> {
    if !lines[start].starts_with('>') {
        return None;
    }
    let mut parts = Vec::new();
    let mut index = start;
    while index < lines.len() && lines[index].starts_with('>') {
        let rest = lines[index].strip_prefix('>').unwrap_or("");
        parts.push(rest.strip_prefix(' ').unwrap_or(rest).to_owned());
        index += 1;
    }
    Some(ReadResult {
        block: MarkdownBlock::Quote {
            inline: parse_inline(&parts.join(" ")),
        },
        next: index,
    })
}

fn read_paragraph(lines: &[String], start: usize) -> Option<ReadResult> {
    let mut parts = Vec::new();
    let mut index = start;
    while index < lines.len()
        && !is_blank(&lines[index])
        && !(index > start && (starts_block(&lines[index]) || is_table_start(lines, index)))
    {
        parts.push(lines[index].trim().to_owned());
        index += 1;
    }
    (!parts.is_empty()).then_some(ReadResult {
        block: MarkdownBlock::Paragraph {
            inline: parse_inline(&parts.join(" ")),
        },
        next: index,
    })
}

/// README の文字列をブロックへ分ける。対応しない記法は素の段落として残す。
pub fn parse_markdown(source: &str) -> Vec<MarkdownBlock> {
    let normalized = source.replace("\r\n", "\n");
    let lines = normalized
        .split('\n')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut blocks = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if is_blank(&lines[index]) {
            index += 1;
            continue;
        }
        let result = read_code(&lines, index)
            .or_else(|| read_heading(&lines, index))
            .or_else(|| read_rule(&lines, index))
            .or_else(|| read_table(&lines, index))
            .or_else(|| read_list(&lines, index))
            .or_else(|| read_quote(&lines, index))
            .or_else(|| read_paragraph(&lines, index));
        if let Some(result) = result {
            blocks.push(result.block);
            index = result.next;
        } else {
            index += 1;
        }
    }
    blocks
}
