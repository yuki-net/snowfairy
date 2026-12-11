//! arch-checker の CLI。
//!
//! 既定はリポジトリルート（`.git` を上にたどって見つける）を全走査し、違反が
//! 1 件でもあれば exit 1。違反は rustc / cargo と同じ形で出力する。

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arch_checker::{Diagnostic, ReportFormat, SourceTree, run};

const USAGE: &str = "\
arch-checker — crates/sf-* のアーキテクチャ規則を検査する

Usage: arch-checker [OPTIONS]

Options:
  --root <DIR>         リポジトリルート（既定: .git を上にたどって見つける）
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
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => root = Some(path_value(&mut arguments, "--root")?),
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
    let diagnostics = run(&workspace)?;
    for diagnostic in &diagnostics {
        println!("{}", diagnostic.render());
    }
    eprintln!("arch-checker: {} 件の違反", diagnostics.len());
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
