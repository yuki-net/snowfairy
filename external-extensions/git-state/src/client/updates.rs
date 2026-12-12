use ext_git_contract::{GitSnapshot, GitUpdate};

use super::GitSession;

pub(crate) fn apply_git_status(current: &mut Option<GitSnapshot>, incoming: GitSnapshot) -> bool {
    if current
        .as_ref()
        .is_some_and(|status| status.revision >= incoming.revision)
    {
        return false;
    }
    *current = Some(incoming);
    true
}

impl GitSession {
    pub fn apply_git_update(&mut self, update: GitUpdate) -> bool {
        let statuses = match update {
            GitUpdate::Snapshot(statuses) => statuses,
            GitUpdate::Changed(status) => vec![status],
            GitUpdate::RepositoriesChanged => return false,
            GitUpdate::WorktreesChanged => return false,
        };
        let mut changed = false;
        for item in statuses {
            if self.workspace_id.as_ref() != Some(&item.status.workspace_id) {
                continue;
            }
            let mut repository_applied = false;
            if let Some((_, current)) = self
                .repository_statuses
                .iter_mut()
                .find(|(repository, _)| repository.id == item.repository_id)
            {
                if item.status.revision > current.revision {
                    *current = item.status.clone();
                    repository_applied = true;
                    changed = true;
                }
            } else if let Some(repository) = self
                .repositories
                .iter()
                .find(|repository| repository.id == item.repository_id)
                .cloned()
            {
                self.repository_statuses
                    .push((repository, item.status.clone()));
                repository_applied = true;
                changed = true;
            }
            if repository_applied {
                self.repository_errors
                    .retain(|(repository, _)| repository.id != item.repository_id);
            }
            if item.repository_id == "root" {
                changed |= apply_git_status(&mut self.status, item.status);
            } else if let Some(worktree) = item.status.worktree_id.as_ref()
                && let Some((_, current)) = self
                    .worktree_statuses
                    .iter_mut()
                    .find(|(id, _)| id == worktree)
                && item.status.revision > current.revision
            {
                *current = item.status;
                changed = true;
            }
        }
        changed
    }
}
