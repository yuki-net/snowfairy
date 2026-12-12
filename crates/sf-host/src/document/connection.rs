//! `DocumentConnection` 実装。Host への要求を Document 操作へ対応づける。

use std::{
    ops::Range,
    path::{Path, PathBuf},
};

use ::sf_protocol::document::{DocumentCache, DocumentConnection, DocumentError, Revision};
use sf_protocol::editor_core::DocumentId;

use super::HostDocuments;

impl DocumentConnection for HostDocuments {
    fn fork(&self) -> std::sync::Arc<dyn DocumentConnection> {
        std::sync::Arc::new(Self::new(self.host.clone()))
    }
    fn workspace(
        &self,
        root: &Path,
    ) -> Result<sf_protocol::editor_core::WorkspaceId, DocumentError> {
        self.host
            .register_workspace(root)
            .map(|id| sf_protocol::editor_core::WorkspaceId::new(id.as_str()))
            .map_err(|error| DocumentError::io(error.to_string()))
    }
    fn create(&self, root: Option<&Path>) -> Result<DocumentCache, DocumentError> {
        let root = match root {
            Some(root) => root.to_owned(),
            None => self
                .host
                .default_root()
                .map_err(|error| DocumentError::io(error.to_string()))?,
        };
        let root = self
            .host
            .normalize_path(&root)
            .map_err(|error| DocumentError::io(error.to_string()))?;
        let client = self
            .connect(&root)
            .map_err(|error| DocumentError::io(error.to_string()))?;
        let response = Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentUntitled(
                sf_protocol::wire::DocumentUntitledRequest {
                    workspace_id: client.workspace_id().clone(),
                },
            ),
        )?;
        let sf_protocol::wire::ResponseBody::DocumentUntitled(response) = response else {
            return Err(DocumentError::io("Document 応答が不正です"));
        };
        let mut cache = self.cache(client, root, response.document)?;
        cache.reused = false;
        Ok(cache)
    }

    fn open(&self, path: &Path) -> Result<DocumentCache, DocumentError> {
        let path = self
            .host
            .normalize_file(path)
            .map_err(|error| DocumentError::io(error.to_string()))?;
        let parent = path
            .parent()
            .ok_or_else(|| DocumentError::io("親ディレクトリがありません"))?;
        let (root, _) = self
            .host
            .directory(parent)
            .map_err(|error| DocumentError::io(error.to_string()))?;
        let client = self.connect(&root)?;
        let relative = relative(&root, &path)?;
        let response = Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentOpen(sf_protocol::wire::DocumentOpenRequest {
                workspace_id: client.workspace_id().clone(),
                path: relative,
            }),
        )?;
        let sf_protocol::wire::ResponseBody::DocumentOpen(response) = response else {
            return Err(DocumentError::io("Document 応答が不正です"));
        };
        let mut cache = self.cache(client, root, response.document)?;
        cache.reused = response.reused;
        Ok(cache)
    }

    fn attach(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        if self.resource(id).is_ok()
            && let Ok(cache) = self.inspect(id)
        {
            return Ok(cache);
        }
        let mut roots = self
            .host
            .roots()
            .map_err(|error| DocumentError::io(error.to_string()))?;
        roots.sort_by(|left, right| left.0.cmp(&right.0));
        for (root, workspace_id) in roots {
            let Ok(client) = self.connection(workspace_id) else {
                continue;
            };
            let document_id = sf_protocol::wire::DocumentId::try_new(id.as_str())
                .map_err(|_| DocumentError::io("Document ID が不正です"))?;
            if let Ok(sf_protocol::wire::ResponseBody::DocumentInspect(response)) = Self::request(
                &client,
                sf_protocol::wire::RequestBody::DocumentInspect(
                    sf_protocol::wire::DocumentInspectRequest { document_id },
                ),
            ) {
                return self.cache(client, root, response.document);
            }
        }
        Err(DocumentError::io("Document がありません"))
    }

    fn claim(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        let (client, _, document_id) = self.resource(id)?;
        Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentClaim(
                sf_protocol::wire::DocumentClaimRequest { document_id },
            ),
        )?;
        self.inspect(id)
    }

    fn release(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        let (client, _, document_id) = self.resource(id)?;
        Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentRelease(
                sf_protocol::wire::DocumentReleaseRequest { document_id },
            ),
        )?;
        self.inspect(id)
    }

    fn edit(
        &self,
        id: &DocumentId,
        revision: Revision,
        range: Range<usize>,
        replacement: &str,
    ) -> Result<DocumentCache, DocumentError> {
        let (client, _, document_id) = self.resource(id)?;
        let edit = sf_protocol::wire::DocumentTextEdit::try_new(
            range.start as u64,
            range.end as u64,
            replacement,
        )
        .map_err(|error| DocumentError::io(error.to_string()))?;
        let transaction = sf_protocol::wire::DocumentTransaction::try_new(vec![edit])
            .map_err(|error| DocumentError::io(error.to_string()))?;
        Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentEdit(sf_protocol::wire::DocumentEditRequest {
                document_id,
                base_revision: sf_protocol::wire::Revision::new(revision.number()),
                transaction,
            }),
        )?;
        self.inspect(id)
    }

    fn history(
        &self,
        id: &DocumentId,
        revision: Revision,
        undo: bool,
    ) -> Result<DocumentCache, DocumentError> {
        let (client, _, document_id) = self.resource(id)?;
        let request = sf_protocol::wire::DocumentHistoryRequest {
            document_id,
            base_revision: sf_protocol::wire::Revision::new(revision.number()),
        };
        Self::request(
            &client,
            if undo {
                sf_protocol::wire::RequestBody::DocumentUndo(request)
            } else {
                sf_protocol::wire::RequestBody::DocumentRedo(request)
            },
        )?;
        self.inspect(id)
    }

    fn save(
        &self,
        id: &DocumentId,
        revision: Revision,
        path: Option<PathBuf>,
    ) -> Result<DocumentCache, DocumentError> {
        let (client, root, document_id) = self.resource(id)?;
        let base_revision = sf_protocol::wire::Revision::new(revision.number());
        let request = if let Some(path) = path {
            let path = self
                .host
                .normalize_file(&path)
                .map_err(|error| DocumentError::io(error.to_string()))?;
            if !path.starts_with(&root) {
                let parent = path
                    .parent()
                    .ok_or_else(|| DocumentError::io("親ディレクトリがありません"))?;
                let (destination, _) = self
                    .host
                    .connect_directory(parent)
                    .map_err(|error| DocumentError::io(error.to_string()))?;
                let destination_root = self
                    .host
                    .root_for(destination.workspace_id())
                    .map_err(|error| DocumentError::io(error.to_string()))?;
                self.host
                    .relocate_document(
                        client.workspace_id().clone(),
                        destination.workspace_id().clone(),
                        document_id.clone(),
                        base_revision,
                        relative(&destination_root, &path)?,
                    )
                    .map_err(|error| match error {
                        sf_host_runtime::BackendServiceError::State(
                            sf_host_runtime::BackendStateError::Document(error),
                        ) => error,
                        sf_host_runtime::BackendServiceError::State(
                            sf_host_runtime::BackendStateError::RevisionConflict(_),
                        ) => DocumentError::conflict("Document revision が競合しています"),
                        sf_host_runtime::BackendServiceError::Rejected(problem)
                            if problem.revision_conflict.is_some()
                                || problem.code.as_str() == "document_conflict" =>
                        {
                            DocumentError::conflict("保存先またはDocument revisionが競合しています")
                        }
                        error => DocumentError::io(error.to_string()),
                    })?;
                return self.attach(id);
            }
            sf_protocol::wire::RequestBody::DocumentSaveAs(
                sf_protocol::wire::DocumentSaveAsRequest {
                    document_id,
                    base_revision,
                    path: relative(&root, &path)?,
                },
            )
        } else {
            sf_protocol::wire::RequestBody::DocumentSave(sf_protocol::wire::DocumentSaveRequest {
                document_id,
                base_revision,
            })
        };
        Self::request(&client, request)?;
        self.inspect(id)
    }

    fn reload(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        let (client, _, document_id) = self.resource(id)?;
        Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentReload(
                sf_protocol::wire::DocumentHistoryRequest {
                    document_id,
                    base_revision: sf_protocol::wire::Revision::new(revision.number()),
                },
            ),
        )?;
        self.inspect(id)
    }

    fn discard(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        let (client, root, document_id) = self.resource(id)?;
        let response = Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentDiscard(
                sf_protocol::wire::DocumentDiscardRequest {
                    document_id,
                    base_revision: sf_protocol::wire::Revision::new(revision.number()),
                },
            ),
        )?;
        let sf_protocol::wire::ResponseBody::DocumentDiscard(response) = response else {
            return Err(DocumentError::io("Document 応答が不正です"));
        };
        self.cache(client, root, response.document)
    }

    fn close(&self, id: &DocumentId) -> Result<(), DocumentError> {
        self.attach(id)?;
        let (client, _, document_id) = self.resource(id)?;
        Self::request(
            &client,
            sf_protocol::wire::RequestBody::DocumentClose(
                sf_protocol::wire::DocumentCloseRequest { document_id },
            ),
        )?;
        self.resources
            .lock()
            .map_err(|_| DocumentError::io("Document 接続 lock に失敗しました"))?
            .remove(id);
        Ok(())
    }

    fn subscribe(&self) -> Option<Box<dyn ::sf_protocol::document::DocumentSubscription>> {
        Some(Box::new(super::HostDocumentSubscription {
            receiver: self.changes.subscribe(),
        }))
    }
}

fn relative(
    root: &Path,
    path: &Path,
) -> Result<sf_protocol::wire::WorkspaceRelativePath, DocumentError> {
    sf_protocol::wire::WorkspaceRelativePath::from_path(
        path.strip_prefix(root)
            .map_err(|_| DocumentError::io("保存先は Workspace 内に指定してください"))?,
    )
    .map_err(|error| DocumentError::io(error.to_string()))
}
