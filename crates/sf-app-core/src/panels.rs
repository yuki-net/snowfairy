//! DesktopとWebで共有するv2宣言パネルの非同期操作。

use sf_protocol::wire::{
    HostV2Panel, HostV2PanelsActionRequest, HostV2PanelsActionResponse, HostV2PanelsListRequest,
    RequestBody, ResponseBody,
};

use sf_client::AsyncHostConnection;

fn error(body: ResponseBody) -> String {
    match body {
        ResponseBody::Error(error) => error
            .detail
            .unwrap_or_else(|| error.code.as_str().to_owned()),
        _ => "宣言パネルの応答が不正です".to_owned(),
    }
}

/// 接続中のv2拡張の宣言パネルをすべて得る。
pub async fn list(connection: &impl AsyncHostConnection) -> Result<Vec<HostV2Panel>, String> {
    match connection
        .request(RequestBody::HostV2PanelsList(HostV2PanelsListRequest {}))
        .await?
    {
        ResponseBody::HostV2PanelsList(response) => Ok(response.panels),
        body => Err(error(body)),
    }
}

/// パネル操作を実行する。戻り値は (確認が必要か, 拡張の応答)。
pub async fn action(
    connection: &impl AsyncHostConnection,
    extension_id: &str,
    action: &str,
    node: &str,
    item: Option<&str>,
    value: Option<&str>,
    confirmed: bool,
) -> Result<HostV2PanelsActionResponse, String> {
    match connection
        .request(RequestBody::HostV2PanelsAction(HostV2PanelsActionRequest {
            extension_id: extension_id.to_owned(),
            action: action.to_owned(),
            node: node.to_owned(),
            item: item.map(str::to_owned),
            value: value.map(str::to_owned),
            confirmed,
        }))
        .await?
    {
        ResponseBody::HostV2PanelsAction(response) => Ok(response),
        body => Err(error(body)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_protocol::wire::{HostV2PanelsListResponse, WorkspaceId};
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

    fn run<T>(future: impl Future<Output = T>) -> T {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = std::pin::pin!(future);
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("mock connection must answer immediately"),
        }
    }

    #[test]
    fn list_returns_panels() {
        let response = HostV2PanelsListResponse { panels: Vec::new() };
        let connection = MockConnection {
            response: ResponseBody::HostV2PanelsList(response.clone()),
        };
        assert_eq!(run(list(&connection)).unwrap(), response.panels);
    }

    #[test]
    fn errors_surface_the_detail() {
        let connection = MockConnection {
            response: ResponseBody::Error(sf_protocol::wire::ProtocolError::new(
                sf_protocol::wire::ErrorCode::try_new(sf_protocol::wire::FORBIDDEN).unwrap(),
            )),
        };
        assert_eq!(
            run(list(&connection)).unwrap_err(),
            sf_protocol::wire::FORBIDDEN
        );
        let _ = WorkspaceId::try_new("workspace-1").unwrap();
    }
}
