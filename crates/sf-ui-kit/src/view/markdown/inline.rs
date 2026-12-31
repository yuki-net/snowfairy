use super::parser::Inline;

/// インラインの装飾を切り出す。対応するのはコード・強調・リンクの 3 つだけ。
pub fn parse_inline(source: &str) -> Vec<Inline> {
    let mut nodes = Vec::new();
    let mut cursor = 0;
    while cursor < source.len() {
        let rest = &source[cursor..];
        let Some((start, end, node)) = find_inline(rest) else {
            nodes.push(Inline::Text(rest.to_owned()));
            break;
        };
        if start > 0 {
            nodes.push(Inline::Text(rest[..start].to_owned()));
        }
        nodes.push(node);
        cursor += end;
    }
    nodes
}

fn find_inline(source: &str) -> Option<(usize, usize, Inline)> {
    let code = find_code(source);
    let strong = find_strong(source);
    let link = find_link(source);
    [code, strong, link]
        .into_iter()
        .flatten()
        .min_by_key(|(start, _, _)| *start)
}

fn find_code(source: &str) -> Option<(usize, usize, Inline)> {
    let open = source.find('`')?;
    let close = source[open + 1..].find('`')? + open + 1;
    if close == open + 1 {
        return None;
    }
    Some((
        open,
        close + 1,
        Inline::Code(source[open + 1..close].to_owned()),
    ))
}

fn find_strong(source: &str) -> Option<(usize, usize, Inline)> {
    let open = source.find("**")?;
    let close = source[open + 2..].find("**")? + open + 2;
    if close == open + 2 {
        return None;
    }
    Some((
        open,
        close + 2,
        Inline::Strong(source[open + 2..close].to_owned()),
    ))
}

fn find_link(source: &str) -> Option<(usize, usize, Inline)> {
    let open = source.find('[')?;
    let close_label = source[open + 1..].find(']')? + open + 1;
    let rest = &source[close_label + 1..];
    if !rest.starts_with('(') {
        return None;
    }
    let close_url = rest[1..].find(')')? + 1;
    let href = &rest[1..close_url];
    if href.is_empty() || href.chars().any(char::is_whitespace) {
        return None;
    }
    Some((
        open,
        close_label + 1 + close_url + 1,
        Inline::Link {
            text: source[open + 1..close_label].to_owned(),
            href: href.to_owned(),
        },
    ))
}
