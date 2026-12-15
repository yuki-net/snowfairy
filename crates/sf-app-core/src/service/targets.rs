//! DesktopとWebで共有する実行ターゲットの非同期操作。

use sf_protocol::wire::{
    RequestBody, ResponseBody, WorkspaceId, WorkspaceTarget, WorkspaceTargetPort,
    WorkspaceTargetsCreateRequest, WorkspaceTargetsDestroyRequest,
    WorkspaceTargetsExecCancelRequest, WorkspaceTargetsExecPollRequest,
    WorkspaceTargetsExecStartRequest, WorkspaceTargetsFsReadRequest,
    WorkspaceTargetsFsWriteRequest, WorkspaceTargetsListRequest, WorkspaceTargetsPortsRequest,
    WorkspaceTargetsResponse, WorkspaceTargetsSelectRequest,
};

use sf_client::AsyncHostConnection;

fn error(body: ResponseBody) -> String {
    match body {
        ResponseBody::Error(error) => error
            .detail
            .unwrap_or_else(|| error.code.as_str().to_owned()),
        _ => "実行ターゲットの応答が不正です".to_owned(),
    }
}

/// 実行ターゲットの一覧を得る。
pub async fn list(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
) -> Result<WorkspaceTargetsResponse, String> {
    match connection
        .request(RequestBody::WorkspaceTargets(WorkspaceTargetsListRequest {
            workspace_id: workspace.clone(),
        }))
        .await?
    {
        ResponseBody::WorkspaceTargets(response) => Ok(response),
        body => Err(error(body)),
    }
}

/// 実行ターゲットを選ぶ。応答は選び直した一覧。
pub async fn select(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    target_id: &str,
) -> Result<WorkspaceTargetsResponse, String> {
    match connection
        .request(RequestBody::WorkspaceTargetsSelect(
            WorkspaceTargetsSelectRequest {
                workspace_id: workspace.clone(),
                target_id: target_id.to_owned(),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsSelect(response) => Ok(response),
        body => Err(error(body)),
    }
}

/// 実行ターゲットを作る。
pub async fn create(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    kind: &str,
    label: Option<&str>,
) -> Result<WorkspaceTarget, String> {
    match connection
        .request(RequestBody::WorkspaceTargetsCreate(
            WorkspaceTargetsCreateRequest {
                workspace_id: workspace.clone(),
                kind: kind.to_owned(),
                label: label.map(str::to_owned),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsCreate(response) => Ok(response.target),
        body => Err(error(body)),
    }
}

/// 実行ターゲットを破棄する。
pub async fn destroy(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    target_id: &str,
) -> Result<(), String> {
    match connection
        .request(RequestBody::WorkspaceTargetsDestroy(
            WorkspaceTargetsDestroyRequest {
                workspace_id: workspace.clone(),
                target_id: target_id.to_owned(),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsDestroy(_) => Ok(()),
        body => Err(error(body)),
    }
}

/// 選択中ターゲットのファイルを読む。戻り値は (path, bytes)。
pub async fn fs_read(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    path: &str,
) -> Result<(String, Vec<u8>), String> {
    match connection
        .request(RequestBody::WorkspaceTargetsFsRead(
            WorkspaceTargetsFsReadRequest {
                workspace_id: workspace.clone(),
                path: path.to_owned(),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsFsRead(response) => {
            use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
            let bytes = BASE64
                .decode(&response.bytes_base64)
                .map_err(|_| "ファイルの応答が不正です".to_owned())?;
            Ok((response.path, bytes))
        }
        body => Err(error(body)),
    }
}

/// 選択中ターゲットへファイルを書く。
pub async fn fs_write(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    path: &str,
    bytes: &[u8],
) -> Result<(), String> {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
    match connection
        .request(RequestBody::WorkspaceTargetsFsWrite(
            WorkspaceTargetsFsWriteRequest {
                workspace_id: workspace.clone(),
                path: path.to_owned(),
                bytes_base64: BASE64.encode(bytes),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsFsWrite(_) => Ok(()),
        body => Err(error(body)),
    }
}

/// 選択中ターゲットが開いた port を得る。
pub async fn ports(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
) -> Result<Vec<WorkspaceTargetPort>, String> {
    match connection
        .request(RequestBody::WorkspaceTargetsPorts(
            WorkspaceTargetsPortsRequest {
                workspace_id: workspace.clone(),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsPorts(response) => Ok(response.ports),
        body => Err(error(body)),
    }
}

/// 選択中ターゲットでコマンドを開始する。戻り値は実行 ID。
pub async fn exec_start(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    program: &str,
    args: &[String],
    cwd: Option<&str>,
) -> Result<String, String> {
    match connection
        .request(RequestBody::WorkspaceTargetsExecStart(
            WorkspaceTargetsExecStartRequest {
                workspace_id: workspace.clone(),
                program: program.to_owned(),
                args: args.to_vec(),
                cwd: cwd.map(str::to_owned),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsExecStart(response) => Ok(response.exec_id),
        body => Err(error(body)),
    }
}

/// 実行の出力を取り出す。戻り値は (bytes, next, exited)。
pub async fn exec_poll(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    exec_id: &str,
    offset: u64,
    max_bytes: u32,
) -> Result<(Vec<u8>, u64, Option<i32>), String> {
    match connection
        .request(RequestBody::WorkspaceTargetsExecPoll(
            WorkspaceTargetsExecPollRequest {
                workspace_id: workspace.clone(),
                exec_id: exec_id.to_owned(),
                offset,
                max_bytes,
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsExecPoll(response) => {
            use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
            let bytes = BASE64
                .decode(&response.data_base64)
                .map_err(|_| "実行の応答が不正です".to_owned())?;
            Ok((bytes, response.next, response.exited))
        }
        body => Err(error(body)),
    }
}

/// 実行を取り消す。
pub async fn exec_cancel(
    connection: &impl AsyncHostConnection,
    workspace: &WorkspaceId,
    exec_id: &str,
) -> Result<(), String> {
    match connection
        .request(RequestBody::WorkspaceTargetsExecCancel(
            WorkspaceTargetsExecCancelRequest {
                workspace_id: workspace.clone(),
                exec_id: exec_id.to_owned(),
            },
        ))
        .await?
    {
        ResponseBody::WorkspaceTargetsExecCancel(_) => Ok(()),
        body => Err(error(body)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_protocol::wire::WorkspaceTargetsResponse;
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct MockConnection {
        response: ResponseBody,
    }

    impl AsyncHostConnection for MockConnection {
        async fn request(&self, _body: RequestBody) -> Result<ResponseBody, String> {
            Ok(self.response.clone())
        }
    }

    fn workspace() -> WorkspaceId {
        WorkspaceId::try_new("workspace-1").unwrap()
    }

    /// 即時応答の future を 1 回の poll で取り出す。
    fn run<T>(future: impl Future<Output = T>) -> T {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = std::pin::pin!(future);
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("mock connection must answer immediately"),
        }
    }

    #[test]
    fn list_returns_the_catalog() {
        let response = WorkspaceTargetsResponse {
            workspace_id: workspace(),
            targets: Vec::new(),
        };
        let connection = MockConnection {
            response: ResponseBody::WorkspaceTargets(response.clone()),
        };
        assert_eq!(run(list(&connection, &workspace())).unwrap(), response);
    }

    #[test]
    fn errors_surface_the_detail() {
        let connection = MockConnection {
            response: ResponseBody::Error(sf_protocol::wire::ProtocolError::new(
                sf_protocol::wire::ErrorCode::try_new(sf_protocol::wire::FORBIDDEN).unwrap(),
            )),
        };
        assert_eq!(
            run(list(&connection, &workspace())).unwrap_err(),
            sf_protocol::wire::FORBIDDEN
        );
    }
}
