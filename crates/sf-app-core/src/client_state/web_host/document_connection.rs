impl DocumentConnection for WebBackend {
    fn fork(&self) -> Arc<dyn DocumentConnection> {
        Arc::new(*self)
    }

    fn workspace(&self, _: &Path) -> Result<WorkspaceId, DocumentError> {
        self.with(|state| state.workspace.clone())
            .map_err(DocumentError::io)
    }

    fn create(&self, _: Option<&Path>) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let local = local_id(&mut replica);
            let document = Document::new();
            let state = DocumentState {
                host: None,
                path: None,
                document,
                acked: String::new(),
                host_revision: ApiRevision::new(0),
                loaded: true,
                external_change: ExternalChange::Unchanged,
                owner: None,
            };
            let cache = cache_of(
                &local,
                &state.document,
                state.external_change,
                state.owner.as_ref(),
                session.as_ref(),
            );
            replica.documents.insert(local, state);
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn open(&self, path: &Path) -> Result<DocumentCache, DocumentError> {
        self.open_document(path)
    }

    fn attach(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            let replica = state.replica.borrow();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            Ok(cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            ))
        })
        .map_err(DocumentError::io)?
    }

    fn claim(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica
                .session
                .clone()
                .ok_or_else(|| DocumentError::io("Sessionが不明です"))?;
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document.host.is_none() {
                return Err(DocumentError::io("HostにDocumentがありません"));
            }
            document.owner = Some(session.clone());
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                Some(&session),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Claim { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn release(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document
                .owner
                .as_ref()
                .is_some_and(|owner| session.as_ref().is_none_or(|session| owner != session))
            {
                return Err(DocumentError::conflict("他のClientが編集中です"));
            }
            document.owner = None;
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Release { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn edit(
        &self,
        id: &DocumentId,
        revision: Revision,
        range: Range<usize>,
        replacement: &str,
    ) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if !document.loaded {
                return Err(DocumentError::io("Hostから読み込み中です"));
            }
            if document.document.revision() != revision {
                return Err(DocumentError::conflict(
                    "Documentのrevisionが競合しています",
                ));
            }
            document
                .document
                .replace_char_range(range, replacement)
                .map_err(|error| DocumentError::io(error.to_string()))?;
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Sync { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn history(
        &self,
        id: &DocumentId,
        revision: Revision,
        undo: bool,
    ) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document.document.revision() != revision {
                return Err(DocumentError::conflict(
                    "Documentのrevisionが競合しています",
                ));
            }
            if undo {
                document.document.undo();
            } else {
                document.document.redo();
            }
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Sync { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn save(
        &self,
        id: &DocumentId,
        revision: Revision,
        _path: Option<PathBuf>,
    ) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document.document.revision() != revision {
                return Err(DocumentError::conflict(
                    "Documentのrevisionが競合しています",
                ));
            }
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Save { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn reload(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document.document.revision() != revision {
                return Err(DocumentError::conflict(
                    "Documentのrevisionが競合しています",
                ));
            }
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Reload { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn discard(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            let document = replica
                .documents
                .get_mut(id)
                .ok_or_else(|| DocumentError::io("Documentがありません"))?;
            if document.document.revision() != revision {
                return Err(DocumentError::conflict(
                    "Documentのrevisionが競合しています",
                ));
            }
            let cache = cache_of(
                id,
                &document.document,
                document.external_change,
                document.owner.as_ref(),
                session.as_ref(),
            );
            let _ = state
                .commands
                .unbounded_send(Command::Discard { local: id.clone() });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }

    fn close(&self, id: &DocumentId) -> Result<(), DocumentError> {
        self.with(|state| {
            ensure_mutation_allowed()?;
            let mut replica = state.replica.borrow_mut();
            if let Some(document) = replica.documents.get(id)
                && let Some(path) = document.path.clone()
            {
                replica.by_path.remove(&path);
            }
            replica.documents.remove(id);
            let _ = state
                .commands
                .unbounded_send(Command::Close { local: id.clone() });
            Ok(())
        })
        .map_err(DocumentError::io)?
    }
}

include!("open_document.rs");

