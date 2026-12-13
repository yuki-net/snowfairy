use super::*;
use std::{
    future::Future,
    task::{Context, Poll, Waker},
};

struct PendingConnection;
impl AsyncHostConnection for PendingConnection {
    async fn request(&self, body: RequestBody) -> Result<ResponseBody, String> {
        match body {
            RequestBody::WorkbenchGet(_) => Ok(ResponseBody::WorkbenchGet(WorkbenchSnapshot {
                revision: 0,
                view: serde_json::Value::Null,
            })),
            RequestBody::WorkbenchPut(_) => std::future::pending().await,
            _ => Err("unexpected request".into()),
        }
    }
}

struct ReconnectConnection {
    snapshot: WorkbenchSnapshot,
    hang_write: bool,
}

impl AsyncHostConnection for ReconnectConnection {
    async fn request(&self, body: RequestBody) -> Result<ResponseBody, String> {
        match body {
            RequestBody::WorkbenchGet(_) => Ok(ResponseBody::WorkbenchGet(self.snapshot.clone())),
            RequestBody::WorkbenchPut(_) if self.hang_write => std::future::pending().await,
            RequestBody::WorkbenchPut(request) => Ok(ResponseBody::WorkbenchPut(
                WorkbenchPutResponse::Updated(WorkbenchSnapshot {
                    revision: request.expected_revision + 1,
                    view: request.view,
                }),
            )),
            _ => Err("unexpected request".into()),
        }
    }
}

#[test]
fn reconnect_retains_pending_view_and_detects_a_remote_change() {
    let initial = ReconnectConnection {
        snapshot: WorkbenchSnapshot {
            revision: 0,
            view: serde_json::Value::Null,
        },
        hang_write: true,
    };
    let remote = ConversationViewState::default();
    let replacement = ReconnectConnection {
        snapshot: WorkbenchSnapshot {
            revision: 1,
            view: serde_json::to_value(&remote).unwrap(),
        },
        hang_write: false,
    };
    let mut sync = AsyncWorkbenchSync::new(&initial);
    let mut context = Context::from_waker(Waker::noop());
    {
        let mut open = std::pin::pin!(sync.open(WorkspaceId::try_new("workspace-1").unwrap()));
        assert!(matches!(
            open.as_mut().poll(&mut context),
            Poll::Ready(Ok(_))
        ));
    }
    let local = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    {
        let mut save = std::pin::pin!(sync.save(local.clone()));
        assert!(save.as_mut().poll(&mut context).is_pending());
    }
    {
        let mut reconnect = std::pin::pin!(sync.reconnect(&replacement));
        assert!(matches!(
            reconnect.as_mut().poll(&mut context),
            Poll::Ready(Ok(None))
        ));
    }
    assert_eq!(sync.pending(), Some(&local));
    assert_eq!(sync.conflict().unwrap().view, Some(remote));
    {
        // 中断値の再送も自動収束し、最新revisionでローカル変更が残る。
        let mut retry = std::pin::pin!(sync.retry_pending());
        assert!(matches!(
            retry.as_mut().poll(&mut context),
            Poll::Ready(Ok(WorkbenchUpdate::Updated(_)))
        ));
    }
    assert!(sync.pending().is_none());
    assert!(sync.conflict().is_none());
    assert_eq!(sync.confirmed().unwrap().view, Some(local));
}

#[test]
fn reconnect_can_retry_a_pending_write_without_a_remote_change() {
    let snapshot = WorkbenchSnapshot {
        revision: 0,
        view: serde_json::Value::Null,
    };
    let initial = ReconnectConnection {
        snapshot: snapshot.clone(),
        hang_write: true,
    };
    let replacement = ReconnectConnection {
        snapshot,
        hang_write: false,
    };
    let mut sync = AsyncWorkbenchSync::new(&initial);
    let mut context = Context::from_waker(Waker::noop());
    {
        let mut open = std::pin::pin!(sync.open(WorkspaceId::try_new("workspace-1").unwrap()));
        assert!(matches!(
            open.as_mut().poll(&mut context),
            Poll::Ready(Ok(_))
        ));
    }
    let local = ConversationViewState::default();
    {
        let mut save = std::pin::pin!(sync.save(local.clone()));
        assert!(save.as_mut().poll(&mut context).is_pending());
    }
    {
        let mut reconnect = std::pin::pin!(sync.reconnect(&replacement));
        assert!(matches!(
            reconnect.as_mut().poll(&mut context),
            Poll::Ready(Ok(None))
        ));
    }
    {
        let mut retry = std::pin::pin!(sync.retry_pending());
        assert!(matches!(
            retry.as_mut().poll(&mut context),
            Poll::Ready(Ok(WorkbenchUpdate::Updated(_)))
        ));
    }
    assert!(sync.pending().is_none());
    assert_eq!(sync.confirmed().unwrap().view, Some(local));
}

#[test]
fn cancelling_an_in_flight_save_retains_the_local_view() {
    let connection = PendingConnection;
    let mut sync = AsyncWorkbenchSync::new(&connection);
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let mut context = Context::from_waker(Waker::noop());
    {
        let mut open = std::pin::pin!(sync.open(workspace));
        assert!(matches!(
            open.as_mut().poll(&mut context),
            Poll::Ready(Ok(_))
        ));
    }
    let view = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    {
        let save = sync.save(view.clone());
        let mut save = std::pin::pin!(save);
        assert!(save.as_mut().poll(&mut context).is_pending());
    }
    assert_eq!(sync.pending(), Some(&view));
    let mut reopen = std::pin::pin!(sync.open(WorkspaceId::try_new("other").unwrap()));
    assert!(matches!(
        reopen.as_mut().poll(&mut context),
        Poll::Ready(Err(_))
    ));
}
