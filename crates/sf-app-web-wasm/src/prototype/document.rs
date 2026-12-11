use super::*;

impl DocumentConnection for PrototypeBackend {
    fn fork(&self) -> Arc<dyn DocumentConnection> {
        Arc::new(self.clone())
    }

    fn workspace(&self, _: &Path) -> Result<WorkspaceId, DocumentError> {
        Ok(WorkspaceId::new("snowfairy-web"))
    }

    fn create(&self, _: Option<&Path>) -> Result<DocumentCache, DocumentError> {
        let mut next = lock(&self.next_document).map_err(DocumentError::io)?;
        let id = DocumentId::new(format!("web-document-{next}"));
        *next += 1;
        drop(next);
        let document = Document::new();
        let mut cache = self.cache(&id, &document)?;
        cache.reused = false;
        lock(&self.documents)
            .map_err(DocumentError::io)?
            .insert(id, document);
        Ok(cache)
    }

    fn open(&self, path: &Path) -> Result<DocumentCache, DocumentError> {
        let mut documents = lock(&self.documents).map_err(DocumentError::io)?;
        if let Some((id, document)) = documents
            .iter()
            .find(|(_, document)| document.path() == Some(path))
        {
            return self.cache(id, document);
        }
        let bytes = {
            let files = lock(&self.files).map_err(DocumentError::io)?;
            files
                .get(path)
                .cloned()
                .ok_or_else(|| DocumentError::io("サンプルファイルが見つかりません"))?
        };
        let document = Document::from_file(
            path.to_owned(),
            FileData {
                fingerprint: fingerprint(&bytes),
                bytes,
            },
        )?;
        let mut next = lock(&self.next_document).map_err(DocumentError::io)?;
        let id = DocumentId::new(format!("web-document-{next}"));
        *next += 1;
        drop(next);
        let mut cache = self.cache(&id, &document)?;
        cache.reused = false;
        documents.insert(id, document);
        Ok(cache)
    }

    fn attach(&self, id: &DocumentId) -> Result<DocumentCache, DocumentError> {
        let documents = lock(&self.documents).map_err(DocumentError::io)?;
        let document = documents
            .get(id)
            .ok_or_else(|| DocumentError::io("Documentが見つかりません"))?;
        self.cache(id, document)
    }

    fn edit(
        &self,
        id: &DocumentId,
        revision: Revision,
        range: Range<usize>,
        replacement: &str,
    ) -> Result<DocumentCache, DocumentError> {
        self.mutate(id, revision, |document| {
            document.replace_char_range(range, replacement).map(|_| ())
        })
    }

    fn history(
        &self,
        id: &DocumentId,
        revision: Revision,
        undo: bool,
    ) -> Result<DocumentCache, DocumentError> {
        self.mutate(id, revision, |document| {
            if undo {
                document.undo();
            } else {
                document.redo();
            }
            Ok(())
        })
    }

    fn save(
        &self,
        id: &DocumentId,
        revision: Revision,
        path: Option<PathBuf>,
    ) -> Result<DocumentCache, DocumentError> {
        self.mutate(id, revision, |document| {
            let path = path
                .or_else(|| document.path().map(Path::to_owned))
                .ok_or_else(|| DocumentError::io("保存先がありません"))?;
            let file = FileData {
                bytes: document.encoded_bytes(),
                fingerprint: fingerprint(&document.encoded_bytes()),
            };
            lock(&self.files)
                .map_err(DocumentError::io)?
                .insert(path.clone(), file.bytes.clone());
            document.mark_saved(path, file.fingerprint);
            Ok(())
        })
    }

    fn reload(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        self.mutate(id, revision, |document| {
            if document.is_dirty() {
                return Err(DocumentError::conflict("未保存の変更があります"));
            }
            let path = document
                .path()
                .ok_or_else(|| DocumentError::io("保存先がありません"))?;
            let files = lock(&self.files).map_err(DocumentError::io)?;
            let bytes = files
                .get(path)
                .ok_or_else(|| DocumentError::io("ファイルが見つかりません"))?;
            document.reload(FileData {
                bytes: bytes.clone(),
                fingerprint: fingerprint(bytes),
            })
        })
    }

    fn discard(&self, id: &DocumentId, revision: Revision) -> Result<DocumentCache, DocumentError> {
        self.mutate(id, revision, |document| {
            let saved = if document.saved_fingerprint().is_some() {
                let path = document
                    .path()
                    .ok_or_else(|| DocumentError::conflict("保存先がありません"))?;
                let files = lock(&self.files).map_err(DocumentError::io)?;
                let bytes = files
                    .get(path)
                    .ok_or_else(|| DocumentError::conflict("保存済みの内容を読み込めません"))?;
                Some(FileData {
                    bytes: bytes.clone(),
                    fingerprint: fingerprint(bytes),
                })
            } else {
                None
            };
            document.discard(saved)
        })
    }

    fn close(&self, id: &DocumentId) -> Result<(), DocumentError> {
        lock(&self.documents).map_err(DocumentError::io)?.remove(id);
        Ok(())
    }
}
