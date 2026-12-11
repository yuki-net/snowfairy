//! Document の request 処理。

use crate::PathSecurityError;

use super::*;

impl BackendState {
    pub(super) fn document_untitled(
        &mut self,
        session: &BackendSession,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let document_id = self.allocate_document_id()?;
        let workspace = self.workspace_mut(session)?;
        let resource = DocumentResource {
            document_id: document_id.clone(),
            path: None,
            document: Document::new(),
            attached_sessions: HashSet::from([session.session_id.clone()]),
            owner: None,
        };
        let snapshot = resource.snapshot(&workspace.summary.workspace_id);
        workspace.documents.insert(document_id, resource);
        let event = workspace.publish(EventBody::DocumentReplaced {
            document: snapshot.clone(),
        })?;
        Ok((
            ResponseBody::DocumentUntitled(DocumentHistoryResponse { document: snapshot }),
            vec![event],
        ))
    }

    pub(super) fn document_inspect(
        &mut self,
        session: &BackendSession,
        document_id: DocumentId,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        {
            let resource = workspace
                .documents
                .get_mut(&document_id)
                .ok_or(BackendStateError::DocumentNotFound)?;
            resource
                .attached_sessions
                .insert(session.session_id.clone());
        }
        let resource = workspace
            .documents
            .get(&document_id)
            .ok_or(BackendStateError::DocumentNotFound)?;
        let snapshot = document_snapshot(workspace, resource)?;
        Ok((
            ResponseBody::DocumentInspect(DocumentHistoryResponse { document: snapshot }),
            Vec::new(),
        ))
    }

    pub(super) fn document_target(
        &self,
        workspace_id: &WorkspaceId,
        path: &WorkspaceRelativePath,
    ) -> Result<PathBuf, BackendStateError> {
        let workspace = self
            .workspaces
            .get(workspace_id)
            .ok_or(BackendStateError::WorkspaceNotFound)?;
        let absolute = workspace.resolver.resolve_new_file(path)?;
        if self.workspaces.iter().any(|(owner, workspace)| {
            owner != workspace_id && workspace.documents.contains_path(&absolute)
        }) {
            return Err(::sf_protocol::document::DocumentError::conflict(
                "別の Workspace が同じ Document を所有しています",
            )
            .into());
        }
        Ok(absolute)
    }

    pub(super) fn document_open(
        &mut self,
        session: &BackendSession,
        path: WorkspaceRelativePath,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let allocated_document_id = self.allocate_document_id()?;
        let absolute = self.document_target(&session.workspace_id, &path)?;
        let workspace = self.workspace_mut(session)?;
        let path = canonical_document_path(&workspace.resolver, &absolute)?;
        let existing = workspace.documents.get_by_path(&absolute).cloned();
        if let Some(document_id) = existing {
            let document = workspace
                .documents
                .get_mut(&document_id)
                .ok_or(BackendStateError::DocumentNotFound)?;
            document
                .attached_sessions
                .insert(session.session_id.clone());
            let snapshot = document.snapshot(&workspace.summary.workspace_id);
            return Ok((
                ResponseBody::DocumentOpen(DocumentOpenResponse {
                    document: snapshot,
                    reused: true,
                }),
                Vec::new(),
            ));
        }
        let data = workspace.files.read_file(&absolute)?;
        let document = Document::from_file(absolute.clone(), data)?;
        let document_id = allocated_document_id;
        let mut resource = DocumentResource::new(document_id.clone(), path.clone(), document);
        resource
            .attached_sessions
            .insert(session.session_id.clone());
        let snapshot = resource.snapshot(&workspace.summary.workspace_id);
        workspace
            .documents
            .insert_path(absolute, document_id.clone());
        workspace.documents.insert(document_id, resource);
        let event = workspace.publish(EventBody::DocumentReplaced {
            document: snapshot.clone(),
        })?;
        Ok((
            ResponseBody::DocumentOpen(DocumentOpenResponse {
                document: snapshot,
                reused: false,
            }),
            vec![event],
        ))
    }

    pub(super) fn document_create(
        &mut self,
        session: &BackendSession,
        path: WorkspaceRelativePath,
        encoding: DocumentEncoding,
        content: String,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let document_id = self.allocate_document_id()?;
        let absolute = self.document_target(&session.workspace_id, &path)?;
        let workspace = self.workspace_mut(session)?;
        let path = canonical_document_path(&workspace.resolver, &absolute)?;
        if workspace.documents.contains_path(&absolute) {
            return Err(::sf_protocol::document::DocumentError::conflict(
                "document already exists in backend state",
            )
            .into());
        }
        if workspace.files.fingerprint(&absolute)?.is_some() {
            return Err(BackendStateError::Document(
                ::sf_protocol::document::DocumentError::conflict("document already exists on disk"),
            ));
        }
        let document = Document::draft(absolute.clone(), content, encoding.into());
        let mut resource = DocumentResource::new(document_id.clone(), path.clone(), document);
        resource
            .attached_sessions
            .insert(session.session_id.clone());
        let snapshot = resource.snapshot(&workspace.summary.workspace_id);
        workspace
            .documents
            .insert_path(absolute, document_id.clone());
        workspace.documents.insert(document_id, resource);
        let event = workspace.publish(EventBody::DocumentReplaced {
            document: snapshot.clone(),
        })?;
        Ok((
            ResponseBody::DocumentCreate(DocumentCreateResponse { document: snapshot }),
            vec![event],
        ))
    }

    pub(super) fn document_claim(
        &mut self,
        session: &BackendSession,
        request: sf_protocol::wire::DocumentClaimRequest,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        let document = workspace.require_attached_document_mut(session, &request.document_id)?;
        document.owner = Some(session.session_id.clone());
        let event = workspace.publish(EventBody::DocumentOwner {
            document_id: request.document_id,
            owner: Some(session.session_id.clone()),
        })?;
        Ok((
            ResponseBody::DocumentClaim(sf_protocol::wire::DocumentCommandResponse::default()),
            vec![event],
        ))
    }

    pub(super) fn document_release(
        &mut self,
        session: &BackendSession,
        request: sf_protocol::wire::DocumentReleaseRequest,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        let document = workspace.require_attached_document_mut(session, &request.document_id)?;
        if document
            .owner
            .as_ref()
            .is_some_and(|owner| owner != &session.session_id)
        {
            return Err(BackendStateError::DocumentNotOwner);
        }
        document.owner = None;
        let event = workspace.publish(EventBody::DocumentOwner {
            document_id: request.document_id,
            owner: None,
        })?;
        Ok((
            ResponseBody::DocumentRelease(sf_protocol::wire::DocumentCommandResponse::default()),
            vec![event],
        ))
    }

    pub(super) fn document_edit(
        &mut self,
        session: &BackendSession,
        request: sf_protocol::wire::DocumentEditRequest,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        let document = workspace.require_attached_document_mut(session, &request.document_id)?;
        if document
            .owner
            .as_ref()
            .is_some_and(|owner| owner != &session.session_id)
        {
            return Err(BackendStateError::DocumentNotOwner);
        }
        require_revision(
            &request.document_id,
            request.base_revision,
            document.revision(),
        )?;
        let edits = request
            .transaction
            .edits()
            .iter()
            .map(|edit| {
                let start = usize::try_from(edit.start_char())
                    .map_err(|_| BackendStateError::CounterOverflow)?;
                let end = usize::try_from(edit.end_char())
                    .map_err(|_| BackendStateError::CounterOverflow)?;
                Ok(TextEdit::new(start..end, edit.replacement()))
            })
            .collect::<Result<Vec<_>, BackendStateError>>()?;
        document.document.apply_transaction(edits)?;
        let revision = document.revision();
        let event_body = EventBody::DocumentEdited {
            document_id: request.document_id.clone(),
            base_revision: request.base_revision,
            revision,
            transaction: request.transaction,
        };
        let event = workspace.publish(event_body)?;
        Ok((
            ResponseBody::DocumentEdit(DocumentEditResponse {
                document_id: request.document_id,
                revision,
            }),
            vec![event],
        ))
    }

    pub(super) fn document_history(
        &mut self,
        session: &BackendSession,
        document_id: DocumentId,
        base_revision: Revision,
        undo: bool,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        let workspace_id = workspace.summary.workspace_id.clone();
        let document = workspace.require_attached_document_mut(session, &document_id)?;
        if document
            .owner
            .as_ref()
            .is_some_and(|owner| owner != &session.session_id)
        {
            return Err(BackendStateError::DocumentNotOwner);
        }
        require_revision(&document_id, base_revision, document.revision())?;
        let changed = if undo {
            document.document.undo()
        } else {
            document.document.redo()
        };
        let snapshot = document.snapshot(&workspace_id);
        let events = if changed {
            vec![workspace.publish(EventBody::DocumentReplaced {
                document: snapshot.clone(),
            })?]
        } else {
            Vec::new()
        };
        let response = DocumentHistoryResponse { document: snapshot };
        Ok((
            if undo {
                ResponseBody::DocumentUndo(response)
            } else {
                ResponseBody::DocumentRedo(response)
            },
            events,
        ))
    }

    pub(super) fn document_close(
        &mut self,
        session: &BackendSession,
        document_id: DocumentId,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        let workspace = self.workspace_mut(session)?;
        let document = workspace.require_attached_document_mut(session, &document_id)?;
        document.attached_sessions.remove(&session.session_id);
        Ok((
            ResponseBody::DocumentClose(DocumentCloseResponse { document_id }),
            Vec::new(),
        ))
    }
}

mod save;
mod snapshot;

pub(super) use snapshot::*;
