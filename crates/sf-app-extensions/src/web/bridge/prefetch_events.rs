use super::*;

impl WebGitBridge {
    /// event を取り込み、必要な先読みを済ませる。`true` は再取得を UI へ伝える。
    pub(crate) async fn ingest(&self, event: &EventEnvelope, generation: u64) -> bool {
        match &event.body {
            EventBody::SnapshotRequired { .. } => {
                let workspace = self.cache.borrow().workspace.clone();
                if let Some(workspace) = workspace {
                    self.cache.borrow_mut().reset(workspace);
                }
                self.prefetch(generation).await;
                return true;
            }
            EventBody::ExtensionEvent {
                workspace_id,
                extension_id,
                topic,
                payload,
                ..
            } if extension_id == ext_git_state::GIT_EXTENSION_ID => {
                let current = self
                    .cache
                    .borrow()
                    .workspace
                    .as_ref()
                    .is_some_and(|workspace| workspace.as_str() == workspace_id.as_str());
                if !current {
                    return false;
                }
                match topic.as_str() {
                    ext_git_state::TOPIC_STATUS_CHANGED => {
                        let Ok(repository) = serde_json::from_value::<GitRepositoryStatus>(
                            payload.clone().into_value(),
                        ) else {
                            return false;
                        };
                        let target = Target {
                            repository: Some(repository.repository_id.clone()),
                            worktree: None,
                        };
                        let key = StatusKey(target.clone());
                        let cached_revision =
                            self.cache.borrow().statuses.get(&key).and_then(|entry| {
                                entry
                                    .as_ref()
                                    .ok()?
                                    .get("snapshot")?
                                    .get("revision")?
                                    .as_u64()
                            });
                        let revision = repository.status.revision;
                        let snapshot = json!(repository.status);
                        self.cache
                            .borrow_mut()
                            .statuses
                            .insert(key, Ok(json!({ "snapshot": snapshot })));
                        // 先読みで同じ revision を既に取り込んでいれば、差分を取り直さない。
                        if cached_revision.is_some_and(|cached| cached >= revision) {
                            return false;
                        }
                        // 同じ path でも content は変わる。古い差分を残さず取り直す。
                        self.cache
                            .borrow_mut()
                            .diffs
                            .retain(|key, _| key.target != target);
                        let mut budget = MAX_PREFETCH_DIFFS;
                        self.prefetch_diffs(generation, &target, &snapshot, &mut budget)
                            .await;
                        self.refresh_actions(generation, &target).await;
                        return false;
                    }
                    ext_git_state::TOPIC_REPOSITORIES_CHANGED => {
                        let repositories = payload.clone().into_value();
                        let unchanged = self
                            .cache
                            .borrow()
                            .repositories
                            .as_ref()
                            .is_some_and(|entry| entry.as_ref().ok() == Some(&repositories));
                        self.cache.borrow_mut().repositories = Some(Ok(repositories.clone()));
                        if unchanged {
                            return false;
                        }
                        let list = repositories
                            .get("repositories")
                            .cloned()
                            .and_then(|value| {
                                serde_json::from_value::<Vec<GitRepositorySnapshot>>(value).ok()
                            })
                            .unwrap_or_default();
                        let mut budget = MAX_PREFETCH_DIFFS;
                        for repository in list {
                            if !self.is_current(generation) {
                                return false;
                            }
                            let key = StatusKey(Target {
                                repository: Some(repository.id.clone()),
                                worktree: None,
                            });
                            if !self.cache.borrow().statuses.contains_key(&key) {
                                self.prefetch_repository(generation, &repository.id, &mut budget)
                                    .await;
                            }
                        }
                        return false;
                    }
                    ext_git_state::TOPIC_WORKTREES_CHANGED => {
                        let mut budget = MAX_PREFETCH_DIFFS;
                        self.prefetch_worktrees(generation, &mut budget).await;
                        return false;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        false
    }

    pub(crate) async fn run(self: Rc<Self>, mut events: impl WebGitEvents) {
        let generation = self.generation();
        self.prefetch(generation).await;
        if !self.is_current(generation) {
            return;
        }
        self.notify_resync();
        while let Some(event) = events.next_event().await {
            if !self.is_current(generation) {
                return;
            }
            self.ingest(&event, generation).await;
            if !self.is_current(generation) {
                return;
            }
            self.forward(&event);
            if self.is_current(generation)
                && matches!(&event.body, EventBody::SnapshotRequired { .. })
            {
                self.notify_resync();
            }
        }
    }
}
