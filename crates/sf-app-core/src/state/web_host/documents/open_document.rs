use super::*;

impl WebBackend {
    pub(super) fn open_document(&self, path: &Path) -> Result<DocumentCache, DocumentError> {
        self.with(|state| {
            let mut replica = state.replica.borrow_mut();
            let session = replica.session.clone();
            if let Some(local) = replica.by_path.get(path).cloned() {
                let state = replica
                    .documents
                    .get(&local)
                    .ok_or_else(|| DocumentError::io("Documentがありません"))?;
                return Ok(cache_of(
                    &local,
                    &state.document,
                    state.external_change,
                    state.owner.as_ref(),
                    session.as_ref(),
                ));
            }
            let local = local_id(&mut replica);
            let document = Document::from_snapshot(
                Some(path.to_owned()),
                String::new(),
                Encoding::Utf8,
                Revision::new(0),
                false,
            );
            let document_state = DocumentState {
                host: None,
                path: Some(path.to_owned()),
                document,
                acked: String::new(),
                host_revision: ApiRevision::new(0),
                loaded: false,
                external_change: ExternalChange::Unchanged,
                owner: None,
            };
            let cache = cache_of(
                &local,
                &document_state.document,
                document_state.external_change,
                document_state.owner.as_ref(),
                session.as_ref(),
            );
            replica.by_path.insert(path.to_owned(), local.clone());
            replica.documents.insert(local.clone(), document_state);
            let _ = state.commands.unbounded_send(Command::Open { local });
            Ok(cache)
        })
        .map_err(DocumentError::io)?
    }
}
