use super::*;

impl WebGitBridge {
    pub(super) fn action(&self, payload: &Value) -> Result<String, GitError> {
        let action = payload
            .get("request")
            .and_then(|request| request.get("action"))
            .ok_or_else(|| GitError::new(GitErrorKind::Io, "Git 操作が不正です"))?;
        let name = action
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| GitError::new(GitErrorKind::Io, "Git 操作が不正です"))?;
        let target = Target::from_payload(payload);
        if let Some(kind) = ActionKind::from_name(name) {
            let key = ActionKey { target, kind };
            let entry = self.cache.borrow().actions.get(&key).cloned();
            return match entry {
                Some(Ok(value)) => Ok(value.to_string()),
                Some(Err(message)) => Err(GitError::new(GitErrorKind::Io, message)),
                None => Err(loading_action()),
            };
        }
        if name == "diff" {
            let path = action
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| GitError::new(GitErrorKind::Io, "Diff path が不正です"))?;
            let key = DiffKey {
                target,
                path: path.to_owned(),
                staged: action
                    .get("staged")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            };
            let entry = self.cache.borrow().diffs.get(&key).cloned();
            return match entry {
                Some(Ok(diff)) => Ok(json!({
                    "result": {
                        "output": "",
                        "diff": diff,
                        "stashes": [],
                    }
                })
                .to_string()),
                Some(Err(message)) => Err(GitError::new(GitErrorKind::Io, message)),
                None => Err(loading_diff()),
            };
        }
        Err(GitError::new(
            GitErrorKind::Unavailable,
            "Web では Git の変更操作はまだ接続していません",
        ))
    }
}

fn loading_diff() -> GitError {
    GitError::new(
        GitErrorKind::Io,
        "差分を読み込み中です。少し待って選び直してください",
    )
}

fn loading_action() -> GitError {
    GitError::new(
        GitErrorKind::Io,
        "Git の情報を読み込み中です。少し待って開き直してください",
    )
}
