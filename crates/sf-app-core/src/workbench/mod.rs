//! DesktopとWebで共有するWorkbenchの非同期操作。

use sf_protocol::wire::{
    RequestBody, ResponseBody, WorkbenchGetRequest, WorkbenchPutRequest, WorkbenchPutResponse,
    WorkbenchSnapshot, WorkspaceId,
};
use sf_protocol::workbench::{
    ConversationViewState, ExplicitResolution, VersionedViewState, WorkbenchReplica,
    WorkbenchSaveIntent, WorkbenchUpdate, WorkbenchWritePlan,
};

use sf_client::AsyncHostConnection;

/// 両Clientで同じ状態遷移を使い、通信失敗やfutureの中断時も未確定値を保持する。
pub struct AsyncWorkbenchSync<'a, C: AsyncHostConnection> {
    connection: &'a C,
    workspace: Option<WorkspaceId>,
    replica: WorkbenchReplica,
}

impl<'a, C: AsyncHostConnection> AsyncWorkbenchSync<'a, C> {
    pub fn new(connection: &'a C) -> Self {
        Self {
            connection,
            workspace: None,
            replica: WorkbenchReplica::default(),
        }
    }

    pub fn pending(&self) -> Option<&ConversationViewState> {
        self.replica.pending()
    }
    pub fn conflict(&self) -> Option<&VersionedViewState> {
        self.replica.conflict()
    }
    pub fn confirmed(&self) -> Option<&VersionedViewState> {
        self.replica.confirmed()
    }

    pub async fn open(&mut self, workspace: WorkspaceId) -> Result<VersionedViewState, String> {
        self.replica.ensure_can_open()?;
        let snapshot = get(self.connection, &workspace).await?;
        self.replica.open(snapshot.clone())?;
        self.workspace = Some(workspace);
        Ok(snapshot)
    }

    pub async fn refresh(&mut self) -> Result<Option<VersionedViewState>, String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("Workspaceが接続されていません")?;
        let snapshot = get(self.connection, workspace).await?;
        self.replica.refresh(snapshot)
    }

    /// 接続を交換する前に正本を再取得し、未確定値と競合を保持する。
    pub async fn reconnect(
        &mut self,
        connection: &'a C,
    ) -> Result<Option<VersionedViewState>, String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("Workspaceが接続されていません")?;
        let snapshot = get(connection, workspace).await?;
        let refreshed = self.replica.refresh(snapshot)?;
        self.connection = connection;
        Ok(refreshed)
    }

    pub async fn save(&mut self, view: ConversationViewState) -> Result<WorkbenchUpdate, String> {
        self.save_with_intent(view, WorkbenchSaveIntent::Explicit)
            .await
    }

    /// 送信意図に応じて競合を自動収束させる保存。`Conflict` を返さず、
    /// 再送またはリモート採用で収束させる。実エラーだけを `Err` で返す。
    pub async fn save_with_intent(
        &mut self,
        view: ConversationViewState,
        intent: WorkbenchSaveIntent,
    ) -> Result<WorkbenchUpdate, String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("Workspaceが接続されていません")?
            .clone();
        let mut plan = self.replica.stage(view)?;
        if let WorkbenchWritePlan::Conflict(_) = plan {
            match intent {
                WorkbenchSaveIntent::Explicit => match self.replica.resolve_explicit_conflict()? {
                    ExplicitResolution::Resend(next) => plan = next,
                    ExplicitResolution::Adopted(remote) => {
                        return Ok(WorkbenchUpdate::Updated(remote));
                    }
                },
                WorkbenchSaveIntent::Autosave => match self.replica.resolve_autosave_conflict()? {
                    Some(next) => plan = next,
                    None => {
                        let remote = self
                            .replica
                            .confirmed()
                            .cloned()
                            .ok_or("Workbenchが初期化されていません")?;
                        return Ok(WorkbenchUpdate::Updated(remote));
                    }
                },
            }
        }
        let WorkbenchWritePlan::Update { revision, view } = plan else {
            return Err("Workbenchの書き込み計画が不正です".into());
        };
        let mut result = update(self.connection, &workspace, revision, &view).await?;
        loop {
            match self.replica.finish(result)? {
                WorkbenchUpdate::Updated(snapshot) => {
                    return Ok(WorkbenchUpdate::Updated(snapshot));
                }
                WorkbenchUpdate::Conflict(_) => match intent {
                    WorkbenchSaveIntent::Explicit => {
                        match self.replica.resolve_explicit_conflict()? {
                            ExplicitResolution::Resend(next) => {
                                let WorkbenchWritePlan::Update { revision, view } = next else {
                                    return Err("Workbenchの書き込み計画が不正です".into());
                                };
                                result =
                                    update(self.connection, &workspace, revision, &view).await?;
                            }
                            ExplicitResolution::Adopted(remote) => {
                                return Ok(WorkbenchUpdate::Updated(remote));
                            }
                        }
                    }
                    WorkbenchSaveIntent::Autosave => {
                        let next = self.replica.resolve_autosave_conflict()?;
                        match next {
                            Some(next) => {
                                let WorkbenchWritePlan::Update { revision, view } = next else {
                                    return Err("Workbenchの書き込み計画が不正です".into());
                                };
                                let follow =
                                    update(self.connection, &workspace, revision, &view).await?;
                                match self.replica.finish(follow)? {
                                    WorkbenchUpdate::Updated(snapshot) => {
                                        return Ok(WorkbenchUpdate::Updated(snapshot));
                                    }
                                    WorkbenchUpdate::Conflict(_) => {
                                        let remote = self.replica.accept_remote()?;
                                        return Ok(WorkbenchUpdate::Updated(remote));
                                    }
                                }
                            }
                            None => {
                                let remote = self
                                    .replica
                                    .confirmed()
                                    .cloned()
                                    .ok_or("Workbenchが初期化されていません")?;
                                return Ok(WorkbenchUpdate::Updated(remote));
                            }
                        }
                    }
                },
            }
        }
    }

    pub fn accept_remote(&mut self) -> Result<VersionedViewState, String> {
        self.replica.accept_remote()
    }

    /// 中断された送信を同じrevisionから再試行する。競合があれば上書きしない。
    pub async fn retry_pending(&mut self) -> Result<WorkbenchUpdate, String> {
        let pending = self
            .replica
            .pending()
            .cloned()
            .ok_or("未確定のWorkbench変更がありません")?;
        self.save(pending).await
    }

    pub async fn retry_local(&mut self) -> Result<WorkbenchUpdate, String> {
        let pending = self.replica.prepare_retry()?;
        self.save(pending).await
    }
}

fn decode(snapshot: WorkbenchSnapshot) -> Result<VersionedViewState, String> {
    Ok(VersionedViewState {
        revision: snapshot.revision,
        view: serde_json::from_value(snapshot.view).map_err(|error| error.to_string())?,
    })
}

pub async fn get(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
) -> Result<VersionedViewState, String> {
    match connection
        .request(RequestBody::WorkbenchGet(WorkbenchGetRequest {
            workspace_id: workspace.clone(),
        }))
        .await?
    {
        ResponseBody::WorkbenchGet(snapshot) => decode(snapshot),
        ResponseBody::Error(error) => Err(error.code.as_str().to_owned()),
        _ => Err("Workbench応答が不正です".to_owned()),
    }
}

pub async fn update(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    expected: u64,
    view: &ConversationViewState,
) -> Result<WorkbenchUpdate, String> {
    let view = sf_protocol::wire::encode_workbench_view(view).map_err(|error| error.to_string())?;
    match connection
        .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
            workspace_id: workspace.clone(),
            expected_revision: expected,
            view,
        }))
        .await?
    {
        ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(snapshot)) => {
            Ok(WorkbenchUpdate::Updated(decode(snapshot)?))
        }
        ResponseBody::WorkbenchPut(WorkbenchPutResponse::Conflict(snapshot)) => {
            Ok(WorkbenchUpdate::Conflict(decode(snapshot)?))
        }
        ResponseBody::Error(error) => Err(error.code.as_str().to_owned()),
        _ => Err("Workbench応答が不正です".to_owned()),
    }
}

#[cfg(test)]
mod tests;
