use std::sync::OnceLock;

mod data;
mod readme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExtensionKind {
    Theme,
    Language,
    Keymap,
    Tooling,
}

#[derive(Clone, Debug)]
pub(crate) struct ExtensionEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub kind: ExtensionKind,
    pub description: String,
    pub readme: String,
    pub bundled: bool,
    pub repository: Option<String>,
    pub stars: u32,
    pub downloads: u32,
    pub updated_at: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ExtensionsSection {
    pub id: &'static str,
    pub label_key: &'static str,
    pub entries: Vec<ExtensionEntry>,
}

const FEATURED_STARS: u32 = 500;

pub(crate) fn entries() -> &'static [ExtensionEntry] {
    static ENTRIES: OnceLock<Vec<ExtensionEntry>> = OnceLock::new();
    ENTRIES.get_or_init(data::build_entries)
}

pub(crate) fn bundled_ids() -> Vec<String> {
    entries()
        .iter()
        .filter(|entry| entry.bundled)
        .map(|entry| entry.id.clone())
        .collect()
}

pub(crate) fn normalize_query(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn matches_query(entry: &ExtensionEntry, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {}",
        entry.name,
        entry.author,
        entry.description,
        entry.repository.as_deref().unwrap_or(""),
        entry.readme
    )
    .to_lowercase();
    query.split_whitespace().all(|term| haystack.contains(term))
}

fn installed(id: &str, enabled: &[String]) -> bool {
    enabled.iter().any(|item| item == id)
}

fn bundled_first(entries: Vec<ExtensionEntry>) -> Vec<ExtensionEntry> {
    let mut entries = entries;
    entries.sort_by(|a, b| {
        b.bundled
            .cmp(&a.bundled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

fn by_stars_desc(entries: Vec<ExtensionEntry>) -> Vec<ExtensionEntry> {
    let mut entries = entries;
    entries.sort_by(|a, b| {
        b.stars
            .cmp(&a.stars)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

pub(crate) fn build_sections(
    entries: &[ExtensionEntry],
    query: &str,
    enabled: &[String],
) -> Vec<ExtensionsSection> {
    if !query.is_empty() {
        let matched = entries
            .iter()
            .filter(|entry| matches_query(entry, query))
            .cloned()
            .collect::<Vec<_>>();
        return if matched.is_empty() {
            Vec::new()
        } else {
            vec![ExtensionsSection {
                id: "results",
                label_key: "extensions.section.results",
                entries: matched,
            }]
        };
    }
    let installed_entries = bundled_first(
        entries
            .iter()
            .filter(|entry| installed(&entry.id, enabled))
            .cloned()
            .collect(),
    );
    let rest = entries
        .iter()
        .filter(|entry| !installed(&entry.id, enabled))
        .cloned()
        .collect::<Vec<_>>();
    let featured = by_stars_desc(
        rest.iter()
            .filter(|entry| entry.stars >= FEATURED_STARS)
            .cloned()
            .collect(),
    );
    let available = rest
        .into_iter()
        .filter(|entry| entry.stars < FEATURED_STARS)
        .collect();
    [
        ExtensionsSection {
            id: "installed",
            label_key: "extensions.section.installed",
            entries: installed_entries,
        },
        ExtensionsSection {
            id: "featured",
            label_key: "extensions.section.featured",
            entries: featured,
        },
        ExtensionsSection {
            id: "available",
            label_key: "extensions.section.available",
            entries: available,
        },
    ]
    .into_iter()
    .filter(|section| !section.entries.is_empty())
    .collect()
}

pub(crate) fn first_of(sections: &[ExtensionsSection]) -> Option<ExtensionEntry> {
    sections
        .iter()
        .find(|section| !section.entries.is_empty())
        .and_then(|section| section.entries.first().cloned())
}

pub(crate) fn format_count(value: u32) -> String {
    if value == 0 {
        return "0".to_owned();
    }
    if value >= 1_000_000 {
        let scaled = value as f64 / 1_000_000.0;
        return if scaled >= 100.0 {
            format!("{}M", scaled.round())
        } else {
            format!("{}M", trim_one_decimal(scaled))
        };
    }
    if value >= 1_000 {
        let scaled = value as f64 / 1_000.0;
        return if scaled >= 100.0 {
            format!("{}k", scaled.round())
        } else {
            format!("{}k", trim_one_decimal(scaled))
        };
    }
    value.to_string()
}

fn trim_one_decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

pub(crate) fn format_updated_at(iso: &str) -> String {
    let bytes = iso.as_bytes();
    if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        iso[..10].to_owned()
    } else {
        iso.to_owned()
    }
}
