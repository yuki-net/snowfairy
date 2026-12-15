use std::{path::PathBuf, sync::Arc};

use sf_protocol::wire::WorkspaceRelativePath;

use crate::{PathProbe, PathSecurityError};

/// Workspace root の中に収まる path だけを解決する。実体の照会は `PathProbe` へ委ねる。
#[derive(Clone)]
pub struct WorkspacePathResolver {
    canonical_root: PathBuf,
    probe: Arc<dyn PathProbe>,
}

impl WorkspacePathResolver {
    pub fn new(root: PathBuf, probe: Arc<dyn PathProbe>) -> Result<Self, PathSecurityError> {
        let canonical_root = probe.canonicalize(&root).map_err(PathSecurityError::Io)?;
        if !probe.is_directory(&canonical_root) {
            return Err(PathSecurityError::InvalidRoot);
        }
        Ok(Self {
            canonical_root,
            probe,
        })
    }

    pub fn root(&self) -> &std::path::Path {
        &self.canonical_root
    }

    pub fn resolve_directory(
        &self,
        relative: Option<&WorkspaceRelativePath>,
    ) -> Result<PathBuf, PathSecurityError> {
        let directory = match relative {
            Some(relative) => self.resolve_existing(relative),
            None => Ok(self.canonical_root.clone()),
        }?;
        if !self.probe.is_directory(&directory) {
            return Err(PathSecurityError::InvalidDirectory);
        }
        Ok(directory)
    }

    pub fn resolve_existing(
        &self,
        relative: &WorkspaceRelativePath,
    ) -> Result<PathBuf, PathSecurityError> {
        let candidate = self.canonical_root.join(relative.as_str());
        let canonical = self
            .probe
            .canonicalize(&candidate)
            .map_err(PathSecurityError::Io)?;
        self.require_inside(canonical)
    }

    pub fn resolve_new_file(
        &self,
        relative: &WorkspaceRelativePath,
    ) -> Result<PathBuf, PathSecurityError> {
        let candidate = self.canonical_root.join(relative.as_str());
        match self.probe.exists_no_follow(&candidate) {
            Ok(true) => return self.resolve_existing(relative),
            Ok(false) => {}
            Err(error) => return Err(PathSecurityError::Io(error)),
        }
        let parent = candidate
            .parent()
            .ok_or(PathSecurityError::WorkspaceEscape)?;
        let canonical_parent = self
            .probe
            .canonicalize(parent)
            .map_err(PathSecurityError::Io)?;
        let canonical_parent = self.require_inside(canonical_parent)?;
        let name = candidate
            .file_name()
            .ok_or(PathSecurityError::WorkspaceEscape)?;
        Ok(canonical_parent.join(name))
    }

    pub fn resolve_scoped_path(
        &self,
        relative: &WorkspaceRelativePath,
    ) -> Result<PathBuf, PathSecurityError> {
        let mut ancestor = self.canonical_root.join(relative.as_str());
        let mut missing = Vec::new();
        loop {
            match self.probe.exists_no_follow(&ancestor) {
                Ok(true) => {
                    let canonical = self
                        .probe
                        .canonicalize(&ancestor)
                        .map_err(PathSecurityError::Io)?;
                    let mut resolved = self.require_inside(canonical)?;
                    if !missing.is_empty() && !self.probe.is_directory(&resolved) {
                        return Err(PathSecurityError::InvalidDirectory);
                    }
                    resolved.extend(missing.into_iter().rev());
                    return Ok(resolved);
                }
                Ok(false) => {
                    let name = ancestor
                        .file_name()
                        .ok_or(PathSecurityError::WorkspaceEscape)?
                        .to_owned();
                    missing.push(name);
                    if !ancestor.pop() {
                        return Err(PathSecurityError::WorkspaceEscape);
                    }
                }
                Err(error) => return Err(PathSecurityError::Io(error)),
            }
        }
    }

    fn require_inside(&self, candidate: PathBuf) -> Result<PathBuf, PathSecurityError> {
        if candidate.starts_with(&self.canonical_root) {
            Ok(candidate)
        } else {
            Err(PathSecurityError::WorkspaceEscape)
        }
    }
}
