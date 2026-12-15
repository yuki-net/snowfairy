use crate::adapter::remote_targets;
use crate::model::dispatch_error::public_dispatch_error;
use crate::{BackendHost, InvitationMaterial, InviteListener};
use sf_host_remote::{
    BackendRemoteHandler, RemoteRequestHandler, RemoteResponseFuture, RemoteSubscriptionFuture,
    SessionGrant, SharedRemoteAuth,
};
use sf_host_runtime::{BackendServiceError, BackendSession, BackendStateError};
use sf_protocol::wire::*;
use std::{path::Path, sync::Arc};

mod body;
mod invite;

pub struct HostRemoteHandler {
    host: BackendHost,
    inner: BackendRemoteHandler,
    auth: Option<SharedRemoteAuth>,
    invitation: Option<Arc<InvitationMaterial>>,
    listener: Option<Arc<InviteListener>>,
}
impl HostRemoteHandler {
    pub fn new(host: BackendHost) -> Self {
        let inner = BackendRemoteHandler::new(host.service())
            .with_path_extensions(host.path_extension_ids());
        Self {
            host,
            inner,
            auth: None,
            invitation: None,
            listener: None,
        }
    }

    /// managed Host が所有する認証サービスを管理操作へ公開する。
    pub fn with_auth(mut self, auth: SharedRemoteAuth) -> Self {
        self.auth = Some(auth);
        self
    }

    /// 待受開始後に確定した案内先を、招待の材料として公開する。
    pub fn with_invitation(mut self, invitation: Arc<InvitationMaterial>) -> Self {
        self.invitation = Some(invitation);
        self
    }

    /// 招待の発行に合わせて開く、loopback 以外の待受を公開する。
    pub fn with_listener(mut self, listener: Arc<InviteListener>) -> Self {
        self.listener = Some(listener);
        self
    }
}
impl RemoteRequestHandler for HostRemoteHandler {
    fn handle(&self, grant: SessionGrant, request: RequestEnvelope) -> RemoteResponseFuture<'_> {
        // 拡張イベントの発行は extension_id を呼び出し元が自由に選べる。extensions.execute
        // だけを条件にすると、Web のように git 能力を持たない Session が `snowfairy.git` を
        // 名乗って Git UI を騙せるため、wire からの発行は host.manage に限る。
        // 拡張自身は broker（extension.event.v1.publish）から発行するので影響しない (#491)。
        if matches!(request.body, RequestBody::HostExtensionEvent(_)) {
            let allowed = grant
                .capabilities()
                .iter()
                .any(|capability| capability.as_str() == capability::HOST_MANAGE);
            if !allowed {
                let id = request.request_id.clone();
                return Box::pin(async move {
                    ResponseEnvelope {
                        request_id: id,
                        body: error(FORBIDDEN),
                    }
                });
            }
            // Git 拡張のイベントは拡張ホストの broker だけが発行する。wire の
            // 発行口は host.manage に限っているため、Client が snowfairy.git を名乗って
            // Git UI に任意の status を流すことはできない。
            return self.inner.handle(grant, request);
        }
        if !matches!(
            request.body,
            RequestBody::HostRegister(_)
                | RequestBody::HostWorktree(_)
                | RequestBody::HostInvite(_)
                | RequestBody::HostAddressList(_)
                | RequestBody::HostDeviceList(_)
                | RequestBody::HostDeviceRevoke(_)
                | RequestBody::HostExtensions(_)
                | RequestBody::HostExtensionSetEnabled(_)
                | RequestBody::HostExtensionCapabilities(_)
                | RequestBody::HostExtensionSetCapability(_)
                | RequestBody::HostExtensionDispatch(_)
                | RequestBody::DocumentRelocate(_)
                | RequestBody::Terminal(_)
        ) && !remote_targets::is_host_handled(&request.body)
            && !remote_targets::is_panels_handled(&request.body)
        {
            return self.inner.handle(grant, request);
        }
        let host = self.host.clone();
        let auth = self.auth.clone();
        let invitation = self.invitation.clone();
        let listener = self.listener.clone();
        Box::pin(async move {
            let id = request.request_id.clone();
            // 拡張の宣言は通常の Client が表示に使う。`host.manage` は要求せず、
            // 読み取り専用の capability だけで許可する。
            let allowed = if matches!(
                request.body,
                RequestBody::HostExtensions(_) | RequestBody::HostExtensionCapabilities(_)
            ) {
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::EXTENSIONS_READ)
            } else if matches!(request.body, RequestBody::HostExtensionDispatch(_)) {
                grant.capabilities().iter().any(|capability| {
                    matches!(
                        capability.as_str(),
                        capability::EXTENSIONS_EXECUTE | capability::HOST_MANAGE
                    )
                })
            } else if matches!(request.body, RequestBody::Terminal(_)) {
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::WORKSPACE_TERMINAL)
            } else if let Some(ok) = remote_targets::allowed(&request.body, &grant) {
                ok
            } else if let Some(ok) = remote_targets::allowed_panels(&request.body, &grant) {
                ok
            } else if matches!(
                request.body,
                RequestBody::HostExtensionSetEnabled(_)
                    | RequestBody::HostExtensionSetCapability(_)
            ) {
                grant.capabilities().iter().any(|capability| {
                    matches!(
                        capability.as_str(),
                        capability::EXTENSIONS_MANAGE | capability::HOST_MANAGE
                    )
                })
            } else if matches!(request.body, RequestBody::HostInvite(_)) {
                // 招待は Workspace を切り替えられる Session に限る。Workspace に閉じた
                // ゲストが切り替え可能な招待を発行すると、範囲外の Workspace へ広げられる。
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::WORKSPACES_SWITCH)
            } else if matches!(request.body, RequestBody::HostAddressList(_)) {
                // 接続先の候補は、認証済みで接続中の Session なら誰でも要求できる。
                true
            } else {
                let owner = grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::HOST_MANAGE);
                owner
                    || (matches!(request.body, RequestBody::HostRegister(_))
                        && grant.capabilities().iter().any(|capability| {
                            capability.as_str() == capability::WORKSPACES_REGISTER
                        }))
            };
            if !allowed {
                return ResponseEnvelope {
                    request_id: id,
                    body: error(FORBIDDEN),
                };
            }
            // 招待を発行するときだけ loopback 以外の待受を開く。候補は待受の確定後に作る。
            if matches!(request.body, RequestBody::HostInvite(_))
                && let Err(body) = invite::open(listener.as_ref()).await
            {
                return ResponseEnvelope {
                    request_id: id,
                    body,
                };
            }
            let body = tokio::task::spawn_blocking(move || {
                body::privileged(request, host, auth, invitation, listener, grant)
            })
            .await
            .unwrap_or_else(|_| error(INTERNAL));
            ResponseEnvelope {
                request_id: id,
                body,
            }
        })
    }
    fn subscribe(&self, grant: SessionGrant) -> RemoteSubscriptionFuture<'_> {
        self.inner.subscribe(grant)
    }
    fn disconnect(&self, grant: &SessionGrant) {
        self.host
            .extension_session_disconnected(grant.session_id(), grant.workspace_id());
        // PTY は残し、切断した接続の操作権だけを解放して再アタッチできるようにする。
        if let Err(error) = self
            .host
            .terminals_service()
            .release_session(grant.session_id().as_str())
        {
            eprintln!("Terminal の操作権を解放できません: {error}");
        }
        self.inner.disconnect(grant);
    }
}
pub(super) fn error(code: &str) -> ResponseBody {
    ResponseBody::Error(ProtocolError::new(
        ErrorCode::try_new(code).expect("built-in error"),
    ))
}

fn web_error(message: String) -> ResponseBody {
    ResponseBody::Error(
        ProtocolError::new(ErrorCode::try_new(INTERNAL).expect("built-in error"))
            .with_detail(message),
    )
}
fn service_error(problem: BackendServiceError) -> ResponseBody {
    match problem {
        BackendServiceError::State(BackendStateError::RevisionConflict(conflict)) => {
            ResponseBody::Error(ProtocolError::revision_conflict(conflict))
        }
        BackendServiceError::State(BackendStateError::Document(problem))
            if problem.kind() == sf_protocol::document::DocumentErrorKind::Conflict =>
        {
            error("document_conflict")
        }
        _ => error(INTERNAL),
    }
}
