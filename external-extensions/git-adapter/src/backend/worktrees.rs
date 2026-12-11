use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use ext_git_contract::{GitError, GitErrorKind, TaskWorktree, WorktreeState};

use crate::support::{git_bytes, git_common_directory, git_text, stable_path_hash};

use super::LocalGitBackend;
use super::status;

pub(super) fn create_worktree(
    backend: &LocalGitBackend,
    repository: &Path,
    task_id: &sf_protocol::editor_core::TaskId,
) -> Result<TaskWorktree, GitError> {
    let status = status::status(repository)?;
    let repository_key = format!("{:016x}", stable_path_hash(&status.root));
    let path = backend
        .worktree_root
        .join(repository_key)
        .join(task_id.as_str());
    if path.exists() {
        return Err(GitError::new(
            GitErrorKind::Conflict,
            format!("Task worktree が既に存在します: {}", path.display()),
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
    }
    let path_text = path.to_string_lossy();
    git_bytes(
        &status.root,
        &["worktree", "add", "--detach", &path_text, &status.head],
    )?;
    let record = TaskWorktree {
        task_id: task_id.clone(),
        repository_root: status.root,
        path,
        base_commit: status.head,
        state: WorktreeState::Active,
        conflict: None,
    };
    backend.save_worktree(&record)?;
    Ok(record)
}

pub(super) fn worktrees(
    backend: &LocalGitBackend,
    repository: &Path,
) -> Result<Vec<TaskWorktree>, GitError> {
    let canonical = status::status(repository)?.root;
    let common = git_common_directory(repository)?;
    let entries = match fs::read_dir(&backend.state_root) {
        Ok(entries) => Some(entries),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(GitError::new(GitErrorKind::Io, error.to_string())),
    };
    let mut records = Vec::new();
    for entry in entries.into_iter().flatten() {
        let entry = entry.map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        if !entry.file_name().to_string_lossy().starts_with("worktree-") {
            continue;
        }
        let record: TaskWorktree = serde_json::from_slice(
            &fs::read(entry.path())
                .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?,
        )
        .map_err(|error| GitError::new(GitErrorKind::InvalidOutput, error.to_string()))?;
        records.push(record);
    }
    let listing = git_bytes(repository, &["worktree", "list", "--porcelain", "-z"])?;
    let mut discovered = Vec::new();
    let mut path = None;
    let mut head = String::new();
    for field in listing.split(|byte| *byte == 0) {
        if let Some(value) = field.strip_prefix(b"worktree ") {
            path = Some(PathBuf::from(std::str::from_utf8(value).map_err(
                |error| GitError::new(GitErrorKind::InvalidOutput, error.to_string()),
            )?));
        } else if let Some(value) = field.strip_prefix(b"HEAD ") {
            head = String::from_utf8_lossy(value).into_owned();
        } else if field.is_empty()
            && let Some(path) = path.take()
            && let Ok(path) = path.canonicalize()
            && path
                != canonical
                    .canonicalize()
                    .unwrap_or_else(|_| canonical.clone())
        {
            if git_common_directory(&path).ok().as_ref() != Some(&common) {
                continue;
            }
            let mut record = records
                .iter()
                .find(|record| {
                    record.state != WorktreeState::Discarded
                        && record.path.canonicalize().ok().as_ref() == Some(&path)
                })
                .cloned()
                .unwrap_or_else(|| TaskWorktree {
                    task_id: sf_protocol::editor_core::TaskId::new(format!(
                        "external-{:016x}",
                        stable_path_hash(&path)
                    )),
                    repository_root: canonical.clone(),
                    path: path.clone(),
                    base_commit: head.clone(),
                    state: WorktreeState::Active,
                    conflict: None,
                });
            // 一覧の正本はGit。保存済みrecordから他Repositoryのpathを認可しない。
            record.repository_root = canonical.clone();
            record.path = path;
            discovered.push(record);
        }
    }
    discovered.sort_by(|left, right| left.task_id.as_str().cmp(right.task_id.as_str()));
    Ok(discovered)
}

pub(super) fn import_file(
    backend: &LocalGitBackend,
    worktree: &TaskWorktree,
    path: &Path,
) -> Result<TaskWorktree, GitError> {
    if path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(GitError::new(
            GitErrorKind::Conflict,
            "取込 path が Workspace 外です",
        ));
    }
    let path_text = path.to_string_lossy();
    let shared_status = git_bytes(
        &worktree.repository_root,
        &["status", "--porcelain=v1", "-z", "--", &path_text],
    )?;
    if !shared_status.is_empty() {
        let mut conflicted = worktree.clone();
        conflicted.state = WorktreeState::Conflict;
        conflicted.conflict = Some(format!(
            "共有Workspaceにも変更があります: {}",
            path.display()
        ));
        backend.save_worktree(&conflicted)?;
        return Err(GitError::new(
            GitErrorKind::Conflict,
            conflicted.conflict.clone().unwrap_or_default(),
        ));
    }
    let source = worktree.path.join(path);
    let destination = worktree.repository_root.join(path);
    if source.is_file() {
        let bytes = fs::read(&source)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        let parent = destination.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        temporary
            .write_all(&bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        temporary
            .persist(&destination)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.error.to_string()))?;
    } else if destination.exists() {
        fs::remove_file(&destination)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
    }
    let mut integrated = worktree.clone();
    integrated.state = WorktreeState::Integrated;
    integrated.conflict = None;
    backend.save_worktree(&integrated)?;
    Ok(integrated)
}

pub(super) fn discard_worktree(
    backend: &LocalGitBackend,
    worktree: &TaskWorktree,
) -> Result<TaskWorktree, GitError> {
    if !status::status(&worktree.path)?.files.is_empty() {
        return Err(GitError::new(
            GitErrorKind::Conflict,
            "未保存・未Commitの変更があるWorktreeは削除できません",
        ));
    }
    if git_text(
        &worktree.path,
        &["branch", "--contains", "HEAD", "--format=%(refname)"],
    )?
    .trim()
    .is_empty()
    {
        return Err(GitError::new(
            GitErrorKind::Conflict,
            "WorktreeのCommitを先にBranchへ保存してください",
        ));
    }
    let path_text = worktree.path.to_string_lossy();
    git_bytes(
        &worktree.repository_root,
        &["worktree", "remove", "--", &path_text],
    )?;
    let mut discarded = worktree.clone();
    discarded.state = WorktreeState::Discarded;
    discarded.conflict = None;
    backend.save_worktree(&discarded)?;
    Ok(discarded)
}
