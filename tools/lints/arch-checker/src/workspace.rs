//! 検査対象の workspace を読み込む。
//!
//! `cargo metadata` は使わない。crate を移動している最中は manifest が壊れて
//! metadata 自体が落ちるため、検査したい対象（自分の manifest とソース）だけを
//! 直接読むほうが安定する。依存は `Cargo.toml` の table をそのまま解釈する。

use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

// 生成物・外部コード・別 workspace。検査対象にしない。
const SKIPPED_DIRECTORIES: &[&str] = &[
    ".git",
    "target",
    "vendor",
    "node_modules",
    "tools",
    "sites",
    "assets",
    "docs",
];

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
                workspace.push_crate(entry.path())?;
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

    fn push_crate(&mut self, path: &Path) -> Result<(), String> {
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
            dependencies: dependencies(&value, &manifest),
            manifest,
        });
        Ok(())
    }
}

/// 検査対象の file か。`SKIPPED_DIRECTORIES` 配下と symlink を外す。
fn is_relevant_entry(entry: &DirEntry) -> bool {
    if entry.depth() > 0 && entry.file_type().is_dir() {
        let Some(name) = entry.file_name().to_str() else {
            return true;
        };
        return !SKIPPED_DIRECTORIES.contains(&name);
    }
    true
}

/// `[dependencies]`・`[dev-dependencies]`・`[build-dependencies]`・
/// `[target.*.dependencies]` を平坦に集める。
fn dependencies(manifest: &toml::Value, text: &str) -> Vec<Dependency> {
    let mut found = Vec::new();
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        collect_table(manifest.get(key), text, &mut found);
    }
    if let Some(targets) = manifest.get("target").and_then(|target| target.as_table()) {
        for target in targets.values() {
            for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
                collect_table(target.get(key), text, &mut found);
            }
        }
    }
    found
}

fn collect_table(table: Option<&toml::Value>, text: &str, found: &mut Vec<Dependency>) {
    let Some(table) = table.and_then(|table| table.as_table()) else {
        return;
    };
    for (key, value) in table {
        let name = value
            .get("package")
            .and_then(|package| package.as_str())
            .unwrap_or(key);
        found.push(Dependency {
            name: name.to_string(),
            line: line_of(text, key),
        });
    }
}

/// manifest 上で `key` を宣言している行。見つからなければ 1 行目。
fn line_of(text: &str, key: &str) -> usize {
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let rest = trimmed
            .strip_prefix(key)
            .or_else(|| trimmed.strip_prefix(&format!("\"{key}\"")));
        let Some(rest) = rest else {
            continue;
        };
        let rest = rest.trim_start();
        if rest.starts_with('=') || rest.starts_with('.') {
            return index + 1;
        }
    }
    1
}
