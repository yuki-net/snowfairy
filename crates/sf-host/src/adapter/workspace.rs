use crate::BackendClient;
use crate::adapter::client::Client;
use ::sf_protocol::workspace::{
    FileEntry, FileEntryKind, WorkspaceError, WorkspaceIdentity, WorkspaceRepository,
};
use sf_protocol::wire::{
    FileTreeKind, FileTreeRequest, RequestBody, ResponseBody, WorkspaceConnectRequest,
    WorkspaceRelativePath,
};
use std::path::Path;

pub(super) struct HostWorkspaces {
    host: BackendClient,
}
impl HostWorkspaces {
    pub fn new(host: BackendClient) -> Self {
        Self { host }
    }

    fn collect(
        client: &Client,
        root: &Path,
        directory: Option<WorkspaceRelativePath>,
        depth: usize,
        output: &mut Vec<FileEntry>,
    ) -> Result<(), WorkspaceError> {
        let response = client
            .request(RequestBody::FileTree(FileTreeRequest {
                workspace_id: client.workspace_id().clone(),
                path: directory,
            }))
            .map_err(problem)?;
        let ResponseBody::FileTree(response) = response else {
            return Err(problem("Workspace tree request rejected"));
        };
        // 並び順と表示対象は Host が返す順を正本にする（sf_protocol::workspace::compare_tree_entries）。
        // Desktop 側で並べ替えると Web と順序がずれるため、ここでは並べ替えない。
        for entry in response.entries {
            let is_directory = matches!(entry.kind, FileTreeKind::Directory);
            output.push(FileEntry {
                path: root.join(entry.path.as_str()),
                relative_path: entry.path.as_str().into(),
                kind: if is_directory {
                    FileEntryKind::Directory
                } else {
                    FileEntryKind::File
                },
                depth,
            });
            if is_directory {
                Self::collect(client, root, Some(entry.path), depth + 1, output)?;
            }
        }
        Ok(())
    }
}
impl WorkspaceRepository for HostWorkspaces {
    fn list_child_entries(
        &self,
        root: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError> {
        let root = self.host.normalize_path(root).map_err(problem)?;
        let client = self.host.connect(&root).map_err(problem)?;
        let depth = directory.map(|path| path.components().count()).unwrap_or(0);
        let path = directory
            .map(|dir| {
                WorkspaceRelativePath::parse(dir.to_string_lossy().replace('\\', "/").as_str())
                    .map_err(problem)
            })
            .transpose()?;
        let response = client
            .request(RequestBody::FileTree(FileTreeRequest {
                workspace_id: client.workspace_id().clone(),
                path,
            }))
            .map_err(problem)?;
        let ResponseBody::FileTree(response) = response else {
            return Err(problem("Workspace tree request rejected"));
        };
        Ok(response
            .entries
            .into_iter()
            .map(|entry| FileEntry {
                path: root.join(entry.path.as_str()),
                relative_path: entry.path.as_str().into(),
                kind: if matches!(entry.kind, FileTreeKind::Directory) {
                    FileEntryKind::Directory
                } else {
                    FileEntryKind::File
                },
                depth,
            })
            .collect())
    }

    fn create_directory(&self, root: &Path, name: &str) -> Result<(), WorkspaceError> {
        let client = self.host.connect(root).map_err(problem)?;
        let path = WorkspaceRelativePath::parse(name).map_err(problem)?;
        let response = client
            .request(RequestBody::CreateDirectory(
                sf_protocol::wire::CreateDirectoryRequest {
                    workspace_id: client.workspace_id().clone(),
                    path,
                },
            ))
            .map_err(problem)?;
        match response {
            ResponseBody::CreateDirectory(_) => Ok(()),
            ResponseBody::Error(error) => Err(problem(error.code.as_str())),
            _ => Err(problem("Unexpected directory response")),
        }
    }

    fn list_tree(&self, root: &Path) -> Result<Vec<FileEntry>, WorkspaceError> {
        let root = self.host.normalize_path(root).map_err(problem)?;
        let client = self.host.connect(&root).map_err(problem)?;
        let mut entries = Vec::new();
        Self::collect(&client, &root, None, 0, &mut entries)?;
        Ok(entries)
    }

    fn identity(&self, root: &Path) -> Result<Option<WorkspaceIdentity>, WorkspaceError> {
        let root = self.host.normalize_path(root).map_err(problem)?;
        let client = self.host.connect(&root).map_err(problem)?;
        let response = client
            .request(RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
                workspace_id: client.workspace_id().clone(),
            }))
            .map_err(problem)?;
        let identity = match response {
            ResponseBody::WorkspaceConnect(response) => response.identity,
            ResponseBody::Error(error) => return Err(problem(error.code.as_str())),
            _ => return Err(problem("Unexpected workspace identity response")),
        };
        Ok(Some(WorkspaceIdentity {
            id: sf_protocol::ids::WorkspaceId::from(identity.workspace_id),
            name: identity.name,
            root_name: identity.root_name,
        }))
    }
}
fn problem(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError::new(error.to_string())
}
