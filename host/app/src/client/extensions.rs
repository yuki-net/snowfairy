//! 拡張の目録・権限・dispatch を Host とやり取りする。

use std::sync::Arc;

use host_runtime::BackendServiceError;
use protocol_wire::{RequestBody, ResponseBody, WorkspaceId};

use super::{BackendClient, EmbeddedExtensionGuard, ExtensionConnection, Source};

/// Host が返した失敗を、設定画面へそのまま出せる理由へ変える。
///
/// 応答の種類だけを見て `Unavailable` に畳むと、権限不足や接続先の食い違いが
/// 「backend worker is unavailable」に化けて原因を追えなくなる。
fn response_error(error: protocol_wire::ProtocolError) -> BackendServiceError {
    BackendServiceError::Connection(
        error
            .detail
            .unwrap_or_else(|| error.code.as_str().to_owned()),
    )
}

impl BackendClient {
    /// 接続中の Host で Web 用の一回限りの招待 URL を発行する。呼び出しは worker で行う。
    ///
    /// URL の組み立ては Host が行う。接続先を省いたときは Host が推奨順の先頭を使う。
    pub fn issue_web_invitation(
        &self,
        workspace: WorkspaceId,
        address: Option<String>,
    ) -> Result<zeroize::Zeroizing<String>, BackendServiceError> {
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostInvite(protocol_wire::HostInviteRequest {
                address,
            }))? {
            ResponseBody::HostInvite(mut response) => {
                Ok(zeroize::Zeroizing::new(std::mem::take(&mut response.url)))
            }
            ResponseBody::Error(error) => Err(response_error(error)),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// 接続中の Host が案内できる接続先アドレスの候補を取得する。招待は発行しない。
    pub fn web_addresses(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<String>, BackendServiceError> {
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostAddressList(
                protocol_wire::HostAddressListRequest {},
            ))? {
            ResponseBody::HostAddressList(response) => Ok(response.addresses),
            ResponseBody::Error(error) => Err(response_error(error)),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// 接続中の Host の認証済み端末を取得する。呼び出しは worker で行う。
    pub fn managed_devices(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<protocol_wire::HostDevice>, BackendServiceError> {
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostDeviceList(
                protocol_wire::HostDeviceListRequest {},
            ))? {
            ResponseBody::HostDeviceList(response) => Ok(response.devices),
            ResponseBody::Error(error) => Err(response_error(error)),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// 端末の資格情報と session を失効し、結果を永続化する。呼び出しは worker で行う。
    pub fn revoke_managed_device(
        &self,
        workspace: WorkspaceId,
        device_id: String,
    ) -> Result<bool, BackendServiceError> {
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostDeviceRevoke(
                protocol_wire::HostDeviceRevokeRequest { device_id },
            ))? {
            ResponseBody::HostDeviceRevoke(response) => Ok(response.revoked),
            ResponseBody::Error(error) => Err(response_error(error)),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// Host の拡張の目録を取得する。呼び出しは worker で行う。
    ///
    /// 返す値は Host の正本を写した宣言であり、Client は表示にだけ使う。
    pub fn extensions(
        &self,
        workspace: WorkspaceId,
    ) -> Result<protocol_wire::HostExtensionsListResponse, BackendServiceError> {
        if let Source::Embedded(host) = &self.source {
            return host.extensions().map_err(BackendServiceError::Connection);
        }
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostExtensions(
                protocol_wire::HostExtensionsListRequest {},
            ))? {
            ResponseBody::HostExtensions(response) => Ok(response),
            ResponseBody::Error(error) => Err(BackendServiceError::Connection(
                error
                    .detail
                    .unwrap_or_else(|| error.code.as_str().to_owned()),
            )),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// 拡張の次回起動時の有効状態を保存する。
    pub fn set_extension_enabled(
        &self,
        workspace: WorkspaceId,
        id: String,
        enabled: bool,
    ) -> Result<protocol_wire::HostExtensionSetEnabledResponse, BackendServiceError> {
        if let Source::Embedded(host) = &self.source {
            return match host.set_extension_enabled(&id, enabled) {
                Ok(Some(_)) => Ok(protocol_wire::HostExtensionSetEnabledResponse { id, enabled }),
                Ok(None) => Err(BackendServiceError::Connection(
                    "extension not found".to_owned(),
                )),
                Err(error) => Err(BackendServiceError::Connection(error)),
            };
        }
        let request = protocol_wire::HostExtensionSetEnabledRequest { id, enabled };
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostExtensionSetEnabled(request))?
        {
            ResponseBody::HostExtensionSetEnabled(response) => Ok(response),
            ResponseBody::Error(error) => Err(BackendServiceError::Connection(
                error
                    .detail
                    .unwrap_or_else(|| error.code.as_str().to_owned()),
            )),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    pub fn extension_capabilities(
        &self,
        workspace: WorkspaceId,
        id: String,
    ) -> Result<protocol_wire::HostExtensionCapabilitiesResponse, BackendServiceError> {
        if let Source::Embedded(host) = &self.source {
            return host
                .extension_capabilities(&id)
                .map_err(BackendServiceError::Connection);
        }
        let request = protocol_wire::HostExtensionCapabilitiesRequest { id: id.clone() };
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostExtensionCapabilities(request))?
        {
            ResponseBody::HostExtensionCapabilities(response) if response.id == id => Ok(response),
            ResponseBody::Error(error) => Err(BackendServiceError::Connection(
                error
                    .detail
                    .unwrap_or_else(|| error.code.as_str().to_owned()),
            )),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    pub fn set_extension_capability(
        &self,
        workspace: WorkspaceId,
        request: protocol_wire::HostExtensionSetCapabilityRequest,
    ) -> Result<protocol_wire::HostExtensionSetCapabilityResponse, BackendServiceError> {
        if let Source::Embedded(host) = &self.source {
            return host
                .set_extension_capability(&request)
                .map_err(BackendServiceError::Connection);
        }
        match self
            .connect_workspace(workspace)?
            .request(RequestBody::HostExtensionSetCapability(request.clone()))?
        {
            ResponseBody::HostExtensionSetCapability(response)
                if response.id == request.id
                    && response.manifest_digest == request.manifest_digest
                    && response.capability == request.capability
                    && response.version == request.version
                    && response.approved == request.approved =>
            {
                Ok(response)
            }
            ResponseBody::Error(error) => Err(BackendServiceError::Connection(
                error
                    .detail
                    .unwrap_or_else(|| error.code.as_str().to_owned()),
            )),
            _ => Err(BackendServiceError::Unavailable),
        }
    }

    /// Host 全体の拡張操作権限を使う。呼び出しは worker で行う。
    pub fn dispatch_extension(
        &self,
        workspace: WorkspaceId,
        request: protocol_wire::HostExtensionDispatchRequest,
    ) -> Result<protocol_wire::HostExtensionDispatchResponse, BackendServiceError> {
        self.open_extension_connection(workspace)?.dispatch(request)
    }

    /// 複数操作を同一の認証済み接続で行う。接続切断後の再認証では Session ID が変わる。
    pub fn open_extension_connection(
        &self,
        workspace: WorkspaceId,
    ) -> Result<ExtensionConnection, BackendServiceError> {
        let client = self.connect_workspace(workspace)?;
        let embedded = match &self.source {
            Source::Embedded(host) => Some(host.clone()),
            _ => None,
        };
        let embedded_guard = embedded.as_ref().map(|host| {
            Arc::new(EmbeddedExtensionGuard {
                host: host.clone(),
                session: client.session_id().expect("embedded client has a session"),
                workspace: client.workspace_id().clone(),
            })
        });
        Ok(ExtensionConnection {
            client,
            embedded,
            _embedded_guard: embedded_guard,
        })
    }
}
