use std::path::{Path, PathBuf};

use ext_git_contract::{
    ChangeKind, ChangedFile, FileDiff, GitError, GitErrorKind, RepositoryStatus,
};

use crate::support::{git_bytes, git_bytes_allow_exit_code, git_text};

pub(super) fn status(repository: &Path) -> Result<RepositoryStatus, GitError> {
    let root = git_text(repository, &["rev-parse", "--show-toplevel"])?;
    let head = git_text(repository, &["rev-parse", "--verify", "HEAD"]).unwrap_or_default();
    let output = git_bytes(
        repository,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )?;
    let fields = output
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty())
        .collect::<Vec<_>>();
    let mut branch = "HEAD".to_owned();
    let mut files = Vec::new();
    let mut index = 0;
    while index < fields.len() {
        let field = fields[index];
        let text = String::from_utf8_lossy(field);
        if let Some(value) = text.strip_prefix("## ") {
            branch = value.split("...").next().unwrap_or(value).to_owned();
            index += 1;
            continue;
        }
        if field.len() < 4 {
            return Err(GitError::new(
                GitErrorKind::InvalidOutput,
                "Git status の形式が不正です",
            ));
        }
        let x = char::from(field[0]);
        let y = char::from(field[1]);
        let path = PathBuf::from(String::from_utf8_lossy(&field[3..]).into_owned());
        let renamed_or_copied = matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C');
        let old_path = if renamed_or_copied {
            index += 1;
            fields
                .get(index)
                .map(|old| PathBuf::from(String::from_utf8_lossy(old).into_owned()))
        } else {
            None
        };
        if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
            files.push(ChangedFile {
                path,
                old_path,
                kind: ChangeKind::Conflicted,
                staged: false,
            });
        } else if x == '?' && y == '?' {
            files.push(ChangedFile {
                path,
                old_path,
                kind: ChangeKind::Untracked,
                staged: false,
            });
        } else {
            for (change, staged) in [(x, true), (y, false)] {
                if change == ' ' {
                    continue;
                }
                let kind = match change {
                    'A' => ChangeKind::Added,
                    'D' => ChangeKind::Deleted,
                    'R' | 'C' => ChangeKind::Renamed,
                    _ => ChangeKind::Modified,
                };
                files.push(ChangedFile {
                    path: path.clone(),
                    old_path: old_path.clone(),
                    kind,
                    staged,
                });
            }
        }
        index += 1;
    }
    Ok(RepositoryStatus {
        root: PathBuf::from(root.trim()),
        branch: git_text(repository, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .map(|name| name.trim().to_owned())
            .unwrap_or(branch),
        head: head.trim().to_owned(),
        files,
    })
}

pub(super) fn diff(repository: &Path, path: &Path) -> Result<FileDiff, GitError> {
    let path_text = path.to_string_lossy();
    let untracked = status(repository)?
        .files
        .iter()
        .any(|file| file.path == path && file.kind == ChangeKind::Untracked);
    let output = if untracked {
        git_bytes_allow_exit_code(
            repository,
            &[
                "diff",
                "--no-index",
                "--no-ext-diff",
                "--no-color",
                "--",
                "/dev/null",
                &path_text,
            ],
            1,
        )?
    } else {
        git_bytes(
            repository,
            &[
                "diff",
                "HEAD",
                "--no-ext-diff",
                "--no-color",
                "--",
                &path_text,
            ],
        )?
    };
    let patch = String::from_utf8_lossy(&output).into_owned();
    let additions = patch
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .count();
    let deletions = patch
        .lines()
        .filter(|line| line.starts_with('-') && !line.starts_with("---"))
        .count();
    Ok(FileDiff {
        path: path.to_owned(),
        additions,
        deletions,
        binary: patch.contains("Binary files"),
        patch,
    })
}
