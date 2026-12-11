use std::cell::RefCell;
use std::rc::Rc;

use sf_client::browser::BrowserConnection;
use sf_protocol::editor_core::DocumentId;
use sf_protocol::wire::{
    DocumentInspectRequest, RequestBody, ResponseBody, WorkbenchPutRequest, WorkbenchPutResponse,
};
use sf_protocol::workbench::{
    ExplicitResolution, WorkbenchSaveIntent, WorkbenchUpdate, WorkbenchWritePlan,
};

use crate::client_state::web_host::api_workspace;
use crate::client_state::web_host::transport::request;
use crate::client_state::web_replica::{Replica, versioned_workbench};

/// 確定済みrevisionを基準にWorkbenchを書き込み、競合は送信意図に応じて自動収束させる。
/// 競合を呼び出し側へ `Err` で返さない。ネットワーク断やディスク障害などの
/// 実エラーだけを `Err` で返し、右下通知の対象にする。
/// ワークスペース切替・切断時は再送ループを回さず、そのまま中断する。
pub(super) async fn write_workbench(
    connection: &BrowserConnection,
    replica: &Rc<RefCell<Replica>>,
    plan: WorkbenchWritePlan,
    intent: WorkbenchSaveIntent,
) -> Result<(), String> {
    let origin = api_workspace(&replica.borrow().workspace);
    let mut plan = match plan {
        WorkbenchWritePlan::Update { .. } => plan,
        // stage 時点で既に競合している場合は、意図に応じた解決から始める。
        WorkbenchWritePlan::Conflict(_) => match resolve_staged_conflict(replica, intent)? {
            Some(next) => next,
            None => return Ok(()),
        },
    };
    // 自動保存は載せ直しの一送まで。二度目の競合はリモート採用で止め、無限ループを防ぐ。
    let mut autosave_resends: u32 = 0;
    loop {
        // ワークスペース切替・切断で複製が差し替わったら、古い送信の再送は止める。
        if api_workspace(&replica.borrow().workspace) != origin {
            return Ok(());
        }
        let (workspace, revision, view) = match plan {
            WorkbenchWritePlan::Update { revision, view } => (origin.clone(), revision, view),
            WorkbenchWritePlan::Conflict(_) => match resolve_staged_conflict(replica, intent)? {
                Some(next) => {
                    plan = next;
                    continue;
                }
                None => return Ok(()),
            },
        };
        let encoded =
            sf_protocol::wire::encode_workbench_view(&view).map_err(|error| error.to_string())?;
        let body = request(
            connection,
            RequestBody::WorkbenchPut(WorkbenchPutRequest {
                workspace_id: workspace,
                expected_revision: revision,
                view: encoded,
            }),
        )
        .await?;
        // 応答待ちの間に Workspace が変わっていたら、古い応答を複製へ適用しない。
        if api_workspace(&replica.borrow().workspace) != origin {
            return Ok(());
        }
        let update = match body {
            ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(snapshot)) => {
                WorkbenchUpdate::Updated(
                    versioned_workbench(snapshot).ok_or("WorkbenchPut応答が不正です")?,
                )
            }
            ResponseBody::WorkbenchPut(WorkbenchPutResponse::Conflict(snapshot)) => {
                WorkbenchUpdate::Conflict(
                    versioned_workbench(snapshot).ok_or("WorkbenchPut応答が不正です")?,
                )
            }
            _ => return Err("WorkbenchPut応答が不正です".into()),
        };
        match replica.borrow_mut().workbench.finish(update)? {
            WorkbenchUpdate::Updated(_) => return Ok(()),
            WorkbenchUpdate::Conflict(_) => match intent {
                WorkbenchSaveIntent::Explicit => {
                    match replica.borrow_mut().workbench.resolve_explicit_conflict()? {
                        ExplicitResolution::Resend(next) => {
                            plan = next;
                        }
                        // 上限超過時はリモート採用で収束し、再送しない。
                        ExplicitResolution::Adopted(_) => return Ok(()),
                    }
                }
                WorkbenchSaveIntent::Autosave => {
                    if autosave_resends >= 1 {
                        // 載せ直し後も競合する場合はリモート採用で収束させる。
                        replica.borrow_mut().workbench.accept_remote()?;
                        return Ok(());
                    }
                    match replica.borrow_mut().workbench.resolve_autosave_conflict()? {
                        Some(next) => {
                            autosave_resends += 1;
                            plan = next;
                        }
                        None => return Ok(()),
                    }
                }
            },
        }
    }
}

/// stage 時点で競合していた場合の解決。送信不要なら `None`。
fn resolve_staged_conflict(
    replica: &Rc<RefCell<Replica>>,
    intent: WorkbenchSaveIntent,
) -> Result<Option<WorkbenchWritePlan>, String> {
    let mut replica = replica.borrow_mut();
    let workbench = &mut replica.workbench;
    match intent {
        WorkbenchSaveIntent::Explicit => match workbench.resolve_explicit_conflict()? {
            ExplicitResolution::Resend(next) => Ok(Some(next)),
            ExplicitResolution::Adopted(_) => Ok(None),
        },
        WorkbenchSaveIntent::Autosave => workbench.resolve_autosave_conflict(),
    }
}

pub(super) async fn refresh_document(
    connection: &BrowserConnection,
    replica: &Rc<RefCell<Replica>>,
    local: &DocumentId,
    preserve_local: bool,
) -> Result<(), String> {
    let host = {
        let replica = replica.borrow();
        replica
            .documents
            .get(local)
            .and_then(|state| state.host.clone())
    };
    let Some(host) = host else {
        return Ok(());
    };
    let body = request(
        connection,
        RequestBody::DocumentInspect(DocumentInspectRequest { document_id: host }),
    )
    .await?;
    let ResponseBody::DocumentInspect(response) = body else {
        return Err("DocumentInspect応答が不正です".into());
    };
    let snapshot = response.document;
    let mut replica = replica.borrow_mut();
    if let Some(state) = replica.documents.get_mut(local) {
        crate::client_state::web_cache::apply_inspection(state, &snapshot, preserve_local);
    }
    Ok(())
}
