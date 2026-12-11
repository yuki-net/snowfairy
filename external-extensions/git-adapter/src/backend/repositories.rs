use std::{
    fs,
    path::{Path, PathBuf},
};

use ext_git_contract::{GitError, GitErrorKind};

use crate::support::git_text;

pub(super) fn discover_repositories(workspace: &Path) -> Result<Vec<PathBuf>, GitError> {
    let root = fs::canonicalize(workspace)
        .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
    let mut candidates = vec![root.clone()];
    for entry in
        fs::read_dir(&root).map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?
    {
        let entry = entry.map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        if entry
            .file_type()
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?
            .is_dir()
        {
            candidates.push(entry.path());
        }
    }
    let mut repositories = Vec::new();
    for candidate in candidates {
        match fs::metadata(candidate.join(".git")) {
            Ok(metadata) if metadata.is_dir() || metadata.is_file() => {}
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(GitError::new(GitErrorKind::Io, error.to_string())),
        };
        let actual = match git_text(&candidate, &["rev-parse", "--show-toplevel"]) {
            Ok(actual) => actual,
            Err(error) if error.kind() == GitErrorKind::NotRepository => continue,
            Err(error) => return Err(error),
        };
        let actual = fs::canonicalize(actual.trim())
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?;
        if actual
            == fs::canonicalize(&candidate)
                .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))?
            && actual.starts_with(&root)
        {
            repositories.push(actual);
        }
    }
    repositories.sort();
    repositories.dedup();
    Ok(repositories)
}
