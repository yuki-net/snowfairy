//! Git 拡張の先読みと event の取り込み。

use super::*;

impl WebGitBridge {
    async fn call(&self, operation: &str, payload: Value) -> Result<Value, String> {
        let payload = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
        let result = self.wire.dispatch(operation, payload).await?;
        serde_json::from_str(&result).map_err(|_| "Git 拡張の応答が不正です".to_owned())
    }

    pub(super) fn is_current(&self, generation: u64) -> bool {
        self.generation.get() == generation
    }

    /// 接続・Workspace の表示に必要な読み取りを先に取り込む。
    pub(crate) async fn prefetch(&self, generation: u64) {
        let repositories = self.call(ext_git_state::OP_REPOSITORIES, json!({})).await;
        let repositories = match repositories {
            Ok(value) => value,
            Err(error) => {
                if self.is_current(generation) {
                    self.cache.borrow_mut().repositories = Some(Err(error));
                }
                return;
            }
        };
        if !self.is_current(generation) {
            return;
        }
        self.cache.borrow_mut().repositories = Some(Ok(repositories.clone()));
        let list = repositories
            .get("repositories")
            .cloned()
            .and_then(|value| serde_json::from_value::<Vec<GitRepositorySnapshot>>(value).ok())
            .unwrap_or_default();
        let mut budget = MAX_PREFETCH_DIFFS;
        for repository in list {
            if !self.is_current(generation) {
                return;
            }
            self.prefetch_repository(generation, &repository.id, &mut budget)
                .await;
        }
        self.prefetch_worktrees(generation, &mut budget).await;
    }

    pub(super) async fn prefetch_repository(&self, generation: u64, id: &str, budget: &mut usize) {
        let target = Target {
            repository: Some(id.to_owned()),
            worktree: None,
        };
        let payload = json!({ "repository_id": id });
        let response = match self.call(ext_git_state::OP_STATUS, payload).await {
            Ok(response) => response,
            Err(error) => {
                if self.is_current(generation) {
                    self.cache
                        .borrow_mut()
                        .statuses
                        .insert(StatusKey(target), Err(error));
                }
                return;
            }
        };
        if !self.is_current(generation) {
            return;
        }
        let Some(snapshot) = snapshot_of(&response) else {
            return;
        };
        self.cache.borrow_mut().statuses.insert(
            StatusKey(target.clone()),
            Ok(json!({ "snapshot": snapshot })),
        );
        self.prefetch_diffs(generation, &target, &snapshot, budget)
            .await;
        // Branch 一覧・履歴・Stash は repository の表示に使う。root 以外も同じ操作で読める。
        self.refresh_actions(generation, &target).await;
    }

    /// Branch 一覧・履歴・Stash を取り直す。status が変わると内容も変わりうる。
    pub(super) async fn refresh_actions(&self, generation: u64, target: &Target) {
        for kind in [
            ActionKind::Branches,
            ActionKind::History,
            ActionKind::Stashes,
        ] {
            if !self.is_current(generation) {
                return;
            }
            let key = ActionKey {
                target: target.clone(),
                kind,
            };
            let mut payload = target.action_payload();
            payload["request"] = json!({
                "action": { "action": kind.name() },
                "expected_head": null,
            });
            let value = self.call(ext_git_state::OP_ACTION, payload).await;
            if self.is_current(generation) {
                self.cache.borrow_mut().actions.insert(key, value);
            }
        }
    }

    pub(super) async fn prefetch_worktrees(&self, generation: u64, budget: &mut usize) {
        let response = match self.call(ext_git_state::OP_WORKTREES, json!({})).await {
            Ok(response) => response,
            Err(error) => {
                if self.is_current(generation) {
                    self.cache.borrow_mut().worktrees = Some(Err(error));
                }
                return;
            }
        };
        if !self.is_current(generation) {
            return;
        }
        self.cache.borrow_mut().worktrees = Some(Ok(response.clone()));
        // Worktree の status は一覧の変化で取り直す。古い差分を残さない。
        self.cache
            .borrow_mut()
            .diffs
            .retain(|key, _| key.target.worktree.is_none());
        let list = response
            .get("worktrees")
            .cloned()
            .and_then(|value| serde_json::from_value::<Vec<WorktreeSnapshot>>(value).ok())
            .unwrap_or_default();
        for tree in list {
            if !self.is_current(generation) {
                return;
            }
            if tree.state == WorktreeState::Discarded {
                continue;
            }
            let target = Target {
                repository: None,
                worktree: Some(tree.worktree_id.clone()),
            };
            let payload = json!({ "worktree_id": tree.worktree_id.as_str() });
            let response = match self.call(ext_git_state::OP_STATUS, payload).await {
                Ok(response) => response,
                Err(error) => {
                    self.cache
                        .borrow_mut()
                        .statuses
                        .insert(StatusKey(target), Err(error));
                    continue;
                }
            };
            if let Some(snapshot) = snapshot_of(&response) {
                self.cache.borrow_mut().statuses.insert(
                    StatusKey(target.clone()),
                    Ok(json!({ "snapshot": snapshot })),
                );
                self.prefetch_diffs(generation, &target, &snapshot, budget)
                    .await;
            }
        }
    }

    pub(super) async fn prefetch_diffs(
        &self,
        generation: u64,
        target: &Target,
        snapshot_value: &Value,
        budget: &mut usize,
    ) {
        let Some(snapshot) = serde_json::from_value::<GitSnapshot>(snapshot_value.clone()).ok()
        else {
            return;
        };
        for file in snapshot.files {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let key = DiffKey {
                target: target.clone(),
                path: file.path.clone(),
                staged: file.staged,
            };
            if self.cache.borrow().diffs.contains_key(&key) {
                *budget += 1;
                continue;
            }
            let mut payload = target.action_payload();
            payload["request"] = json!({
                "action": {
                    "action": "diff",
                    "path": file.path,
                    "staged": file.staged,
                },
                "expected_head": null,
            });
            let result = self.call(ext_git_state::OP_ACTION, payload).await;
            if !self.is_current(generation) {
                return;
            }
            match result {
                Ok(value) => {
                    if let Some(diff) = value
                        .get("result")
                        .and_then(|result| result.get("diff"))
                        .cloned()
                    {
                        let too_large = diff
                            .get("patch")
                            .and_then(Value::as_str)
                            .is_some_and(|patch| patch.len() > MAX_DIFF_BYTES);
                        if too_large {
                            self.cache.borrow_mut().diffs.insert(
                                key,
                                Err("差分が大きすぎるため Web では表示できません".to_owned()),
                            );
                        } else {
                            self.cache.borrow_mut().diffs.insert(key, Ok(diff));
                        }
                    }
                }
                Err(error) => {
                    self.cache.borrow_mut().diffs.insert(key, Err(error));
                }
            }
        }
    }
}
