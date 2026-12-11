//! 検査対象の workspace を読み込む。
//!
//! `cargo metadata` は使わない。crate を移動している最中は manifest が壊れて
//! metadata 自体が落ちるため、検査したい対象（自分の manifest とソース）だけを
//! 直接読むほうが安定する。依存は `Cargo.toml` の table をそのまま解釈する。

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

// 生成物・外部コード。深さに関係なく走査しない。
const ALWAYS_SKIPPED_DIRECTORIES: &[&str] = &[".git", "target", "vendor", "node_modules"];
// リポジトリ直下でだけ走査しない管理ディレクトリ。crate 内の同名 module は走査する。
const ROOT_SKIPPED_DIRECTORIES: &[&str] = &["tools", "sites", "assets", "docs"];

/// 1 つの Rust ソース。
pub struct SourceFile {
    relative: String,
    text: String,
    line_count: usize,
    // syn の解析は必要になったルールだけが要求する（行数・path 規則では不要）。
    syntax: OnceCell<Result<syn::File, String>>,
}

impl SourceFile {
    /// リポジトリルートからの `/` 区切り path。
    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// 構文木。解析できなければ理由を返す。
    pub fn syntax(&self) -> Result<&syn::File, &str> {
        let cell = self
            .syntax
            .get_or_init(|| syn::parse_file(&self.text).map_err(|error| error.to_string()));
        match cell {
            Ok(file) => Ok(file),
            Err(error) => Err(error.as_str()),
        }
    }
}

/// manifest に書かれた 1 依存。
pub struct Dependency {
    /// 依存として参照する名前（`package = "..."` があればその名前）。
    pub name: String,
    /// manifest 上の行番号（1 始まり）。違反位置に使う。
    pub line: usize,
}

/// 1 crate。
pub struct CrateInfo {
    /// `[package].name`。
    pub name: String,
    /// crate のディレクトリ（ルート直下なら空文字）。
    pub directory: String,
    /// manifest の path（ルートからの相対）。
    pub manifest_path: String,
    /// manifest 本文。違反行の特定に使う。
    pub manifest: String,
    /// 通常・開発・ビルド・target 別の全依存。
    pub dependencies: Vec<Dependency>,
}

impl CrateInfo {
    pub fn depends_on(&self, name: &str) -> Option<&Dependency> {
        self.dependencies.iter().find(|dep| dep.name == name)
    }

    /// `directory` がこの crate の中にあるか。
    pub fn contains(&self, directory: &str) -> bool {
        self.directory.is_empty()
            || directory == self.directory
            || directory
                .strip_prefix(&self.directory)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// 検査対象全体。
pub struct SourceTree {
    root: PathBuf,
    files: Vec<SourceFile>,
    directories: BTreeSet<String>,
    crates: Vec<CrateInfo>,
}

impl SourceTree {
    pub fn load(root: &Path) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("{}: ルートを解決できない: {error}", root.display()))?;
        let mut workspace = Self {
            root,
            files: Vec::new(),
            directories: BTreeSet::new(),
            crates: Vec::new(),
        };
        let defaults = workspace_defaults(&workspace.root)?;
        let walker = WalkDir::new(&workspace.root)
            .into_iter()
            .filter_entry(is_relevant_entry);
        for entry in walker {
            let entry = entry.map_err(|error| error.to_string())?;
            if entry.file_type().is_dir() {
                workspace
                    .directories
                    .insert(workspace.relative(entry.path()));
            } else if entry.file_name() == "Cargo.toml" {
                workspace.push_crate(entry.path(), &defaults)?;
            } else if entry.path().extension().is_some_and(|ext| ext == "rs") {
                workspace.push_source(entry.path())?;
            }
        }
        Ok(workspace)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// リポジトリ内の全ディレクトリ（`/` 区切り、ルートは空文字）。
    pub fn directories(&self) -> &BTreeSet<String> {
        &self.directories
    }

    pub fn crates(&self) -> &[CrateInfo] {
        &self.crates
    }

    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn push_source(&mut self, path: &Path) -> Result<(), String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        let line_count = text.lines().count();
        self.files.push(SourceFile {
            relative: self.relative(path),
            text,
            line_count,
            syntax: OnceCell::new(),
        });
        Ok(())
    }

    fn push_crate(
        &mut self,
        path: &Path,
        defaults: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let manifest = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        let value: toml::Value = manifest
            .parse()
            .map_err(|error| format!("{}: TOML として壊れている: {error}", path.display()))?;
        // 「[package] を持つ Cargo.toml」だけを crate とみなす。workspace の
        // 仮想 manifest は package を持たないので自然に外れる。
        let Some(package) = value.get("package").and_then(|package| package.as_table()) else {
            return Ok(());
        };
        let Some(name) = package.get("name").and_then(|name| name.as_str()) else {
            return Err(format!("{}: [package].name が無い", path.display()));
        };
        let manifest_path = self.relative(path);
        let directory = manifest_path
            .strip_suffix("/Cargo.toml")
            .unwrap_or("")
            .to_string();
        self.crates.push(CrateInfo {
            name: name.to_string(),
            directory,
            manifest_path,
            dependencies: dependencies(&value, &manifest, defaults),
            manifest,
        });
        Ok(())
    }
}

/// 検査対象の file か。生成物と、リポジトリ直下の管理ディレクトリを外す。
fn is_relevant_entry(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return true;
    }
    let Some(name) = entry.file_name().to_str() else {
        return true;
    };
    if ALWAYS_SKIPPED_DIRECTORIES.contains(&name) {
        return false;
    }
    !(entry.depth() == 1 && ROOT_SKIPPED_DIRECTORIES.contains(&name))
}

/// ルート workspace の `[workspace.dependencies]`（キー → package 名）。
/// `workspace = true` で継承した依存の実 package 名を解決するために使う。
fn workspace_defaults(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let manifest = root.join("Cargo.toml");
    if !manifest.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(&manifest)
        .map_err(|error| format!("{}: 読めない: {error}", manifest.display()))?;
    let value: toml::Value = text
        .parse()
        .map_err(|error| format!("{}: TOML として壊れている: {error}", manifest.display()))?;
    let mut defaults = BTreeMap::new();
    if let Some(table) = value
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(|dependencies| dependencies.as_table())
    {
        for (key, value) in table {
            let name = value
                .get("package")
                .and_then(|package| package.as_str())
                .unwrap_or(key);
            defaults.insert(key.clone(), name.to_string());
        }
    }
    Ok(defaults)
}

/// `[dependencies]`・`[dev-dependencies]`・`[build-dependencies]`・
/// `[target.*.dependencies]` を平坦に集める。
fn dependencies(
    manifest: &toml::Value,
    text: &str,
    defaults: &BTreeMap<String, String>,
) -> Vec<Dependency> {
    let mut found = Vec::new();
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        collect_table(manifest.get(key), key, text, defaults, &mut found);
    }
    if let Some(targets) = manifest.get("target").and_then(|target| target.as_table()) {
        for (target, value) in targets {
            for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
                let table = format!("target.{target}.{key}");
                collect_table(value.get(key), &table, text, defaults, &mut found);
            }
        }
    }
    found
}

fn collect_table(
    table: Option<&toml::Value>,
    table_name: &str,
    text: &str,
    defaults: &BTreeMap<String, String>,
    found: &mut Vec<Dependency>,
) {
    let Some(table) = table.and_then(|table| table.as_table()) else {
        return;
    };
    for (key, value) in table {
        let name = if let Some(package) = value.get("package").and_then(|package| package.as_str())
        {
            package
        } else if value
            .get("workspace")
            .and_then(|workspace| workspace.as_bool())
            .unwrap_or(false)
        {
            defaults.get(key).map(String::as_str).unwrap_or(key)
        } else {
            key
        };
        found.push(Dependency {
            name: name.to_string(),
            line: dependency_line(text, key, table_name),
        });
    }
}

/// 表ごとに key の宣言行を探す。同じ key が別の表（target 別など）にもあるとき、
/// 違う行を診断に使わない。
fn dependency_line(text: &str, key: &str, table: &str) -> usize {
    let wanted = normalize(table);
    let mut sections = sections(text);
    sections.sort_by_key(|(name, _, _)| if normalize(name) == wanted { 0 } else { 1 });
    let suffix = table.rsplit('.').next().unwrap_or(table);
    for (name, start, end) in &sections {
        let same_table = normalize(name) == wanted;
        let same_suffix = name == suffix || name.ends_with(&format!(".{suffix}"));
        if !same_table && !same_suffix {
            continue;
        }
        for line in *start..=*end {
            if declares_key(text.lines().nth(line - 1).unwrap_or(""), key) {
                return line;
            }
        }
    }
    1
}

/// 表の一覧 `(名前, 本文の開始行, 終了行)`。行は 1 始まり。
fn sections(text: &str) -> Vec<(String, usize, usize)> {
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    let total = text.lines().count().max(1);
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let Some(header) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        else {
            continue;
        };
        if let Some((_, _, end)) = sections.last_mut() {
            *end = index;
        }
        sections.push((header.to_string(), index + 2, total));
    }
    sections
}

fn normalize(table: &str) -> String {
    table.replace(['\'', '"'], "")
}

fn declares_key(line: &str, key: &str) -> bool {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix(key)
        .or_else(|| trimmed.strip_prefix(&format!("\"{key}\"")));
    let Some(rest) = rest else {
        return false;
    };
    let rest = rest.trim_start();
    rest.starts_with('=') || rest.starts_with('.')
}
