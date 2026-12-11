//! arch-checker の CLI。
//!
//! 既定はリポジトリルート（`.git` を上にたどって見つける）を全走査し、違反が
//! 1 件でもあれば exit 1。違反は rustc / cargo と同じ形で出力する。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arch_checker::{Allowlist, Diagnostic, ReportFormat, SourceTree, run};

const DEFAULT_ALLOWLIST: &str = "tools/lints/arch-checker/migration-allowlist.txt";

const USAGE: &str = "\
arch-checker — crates/sf-* のアーキテクチャ規則を検査する

Usage: arch-checker [OPTIONS]

Options:
  --root <DIR>         リポジトリルート（既定: .git を上にたどって見つける）
  --allowlist <FILE>   移行過渡期の除外リスト（既定: <root>/tools/lints/arch-checker/migration-allowlist.txt）
  --no-allowlist       除外リストを使わず、全違反を出す
  --format <FORMAT>    出力形式（text のみ）
  --list-rules         ルール ID と理由カタログの path を出す
  -h, --help           このメッセージ
";

fn main() -> ExitCode {
    match execute() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("arch-checker: {message}");
            ExitCode::from(2)
        }
    }
}

fn execute() -> Result<ExitCode, String> {
    let mut root: Option<PathBuf> = None;
    let mut allowlist_path: Option<PathBuf> = None;
    let mut use_allowlist = true;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => root = Some(path_value(&mut arguments, "--root")?),
            "--allowlist" => allowlist_path = Some(path_value(&mut arguments, "--allowlist")?),
            "--no-allowlist" => use_allowlist = false,
            "--format" => {
                let value = text_value(&mut arguments, "--format")?;
                ReportFormat::parse(&value)
                    .ok_or_else(|| format!("未知の --format `{value}`（text のみ）"))?;
            }
            "--list-rules" => {
                list_rules();
                return Ok(ExitCode::SUCCESS);
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("未知の引数 `{other}`\n\n{USAGE}")),
        }
    }
    let root = match root {
        Some(root) => root,
        None => discover_root()?,
    };
    let workspace = SourceTree::load(&root)?;
    let allowlist = if use_allowlist {
        let path = allowlist_path.unwrap_or_else(|| root.join(DEFAULT_ALLOWLIST));
        if path.exists() {
            let allowlist = Allowlist::load(&path)?;
            validate(&allowlist, &workspace)?;
            allowlist
        } else {
            Allowlist::empty()
        }
    } else {
        Allowlist::empty()
    };
    let diagnostics = run(&workspace, &allowlist)?;
    for diagnostic in &diagnostics {
        println!("{}", diagnostic.render());
    }
    if allowlist.is_empty() {
        eprintln!("arch-checker: {} 件の違反", diagnostics.len());
    } else {
        eprintln!(
            "arch-checker: {} 件の違反（暫定 allowlist {} 件を適用）",
            diagnostics.len(),
            allowlist.len()
        );
    }
    if diagnostics.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    Ok(ExitCode::from(1))
}

fn list_rules() {
    for id in arch_checker::rule_ids() {
        println!("{id}\t{}", Diagnostic::doc_path(id));
    }
}

fn validate(allowlist: &Allowlist, workspace: &SourceTree) -> Result<(), String> {
    let mut problems = allowlist.unknown_rules(arch_checker::rule_ids());
    let mut existing = BTreeSet::new();
    for file in workspace.files() {
        existing.insert(file.relative().to_string());
    }
    for directory in workspace.directories() {
        existing.insert(directory.clone());
    }
    for krate in workspace.crates() {
        existing.insert(krate.manifest_path.clone());
    }
    problems.extend(allowlist.stale_paths(&existing));
    problems.extend(allowlist.outside_legacy());
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "allowlist が壊れている\n  {}",
            problems.join("\n  ")
        ))
    }
}

fn path_value(arguments: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    text_value(arguments, flag).map(PathBuf::from)
}

fn text_value(arguments: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    arguments
        .next()
        .ok_or_else(|| format!("{flag} には値が要る"))
}

/// `.git` を持つディレクトリを上にたどってルートにする。worktree の `.git` は file でもよい。
fn discover_root() -> Result<PathBuf, String> {
    let start = std::env::current_dir().map_err(|error| error.to_string())?;
    find_root(&start).ok_or_else(|| format!("{}: .git を持つルートが見つからない", start.display()))
}

fn find_root(start: &Path) -> Option<PathBuf> {
    for directory in start.ancestors() {
        if directory.join(".git").exists() {
            return Some(directory.to_path_buf());
        }
    }
    None
}
