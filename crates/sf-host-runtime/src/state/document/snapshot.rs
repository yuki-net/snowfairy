use super::*;

/// Document の Snapshot を作り、実ファイルとの差分を外部変更として反映する。
pub(crate) fn document_snapshot(
    workspace: &WorkspaceState,
    resource: &DocumentResource,
) -> Result<sf_protocol::wire::DocumentSnapshot, BackendStateError> {
    let mut snapshot = resource.snapshot(&workspace.summary.workspace_id);
    let missing_root = std::fs::symlink_metadata(workspace.resolver.root())
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    let actual = if missing_root {
        Ok(None)
    } else if let Some(path) = &resource.path {
        match workspace.resolver.resolve_scoped_path(path) {
            Ok(absolute) => workspace
                .files
                .metadata(&absolute)
                .map_err(|error| error.to_string()),
            Err(error) if matches!(&error, PathSecurityError::WorkspaceEscape) => {
                return Err(error.into());
            }
            // Workspace 内でも親ディレクトリの置換などで解決できない path は、
            // その文書だけ読取不能として扱い、Snapshot 全体を失敗させない。
            Err(error) => Err(error.to_string()),
        }
    } else {
        Ok(None)
    };
    let external_change = match actual {
        Ok(metadata) => resource.document.external_change_metadata(
            metadata.map(|metadata| (metadata.byte_len, metadata.modified_nanos)),
        ),
        Err(error) => {
            // 読み取りエラーは削除と区別できるよう記録し、復旧自体は継続する。
            eprintln!(
                "Documentの外部変更を確認できません: {}: {error}",
                resource
                    .path
                    .as_ref()
                    .map_or_else(|| "<untitled>".to_owned(), |path| path.as_str().to_owned())
            );
            if resource.document.has_saved_fingerprint() {
                ::sf_protocol::document::ExternalChange::Modified
            } else {
                ::sf_protocol::document::ExternalChange::Unchanged
            }
        }
    };
    snapshot.external_change = match external_change {
        ::sf_protocol::document::ExternalChange::Unchanged => {
            sf_protocol::wire::DocumentExternalChange::Unchanged
        }
        ::sf_protocol::document::ExternalChange::Modified => {
            sf_protocol::wire::DocumentExternalChange::Modified
        }
        ::sf_protocol::document::ExternalChange::Deleted => {
            sf_protocol::wire::DocumentExternalChange::Deleted
        }
    };
    Ok(snapshot)
}
