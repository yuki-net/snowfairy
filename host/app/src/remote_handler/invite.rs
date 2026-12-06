//! 招待の発行と、招待に載せられる接続先の列挙。

use crate::{InvitationMaterial, InviteListener, InviteUrlError};
use host_remote::SharedRemoteAuth;
use protocol_wire::*;
use std::sync::Arc;

/// 招待と、案内できる接続先の一覧でだけ、loopback 以外の待受を開く。
///
/// 候補に載せる port は待受を開くまで決まらない。開かずに返すと loopback だけを
/// 案内してしまい、選ばれた接続先で招待を組めなくなる。
pub(super) async fn open_for(
    request: &RequestBody,
    listener: Option<&Arc<InviteListener>>,
) -> Result<(), ResponseBody> {
    if !matches!(
        request,
        RequestBody::HostInvite(_) | RequestBody::HostAddressList(_)
    ) {
        return Ok(());
    }
    open(listener).await
}

/// 招待を発行する前に、loopback 以外の待受を開く。
///
/// 開けないときは招待を組まず、失敗の応答を返す。
pub(super) async fn open(listener: Option<&Arc<InviteListener>>) -> Result<(), ResponseBody> {
    let Some(listener) = listener else {
        return Ok(());
    };
    listener.open().await.map_err(|problem| {
        eprintln!("外部待受を開けません: {problem}");
        super::error(INTERNAL)
    })
}

/// 一回限りの招待を発行する。URL の組み立ては Host が行う。
///
/// 外部待受は呼び出し側が先に開く。ここでは token の期限を待受の寿命へ写し、
/// 途中で失敗したら開いた待受を取り下げる。
pub(super) fn invite(
    auth: Option<SharedRemoteAuth>,
    invitation: Option<Arc<InvitationMaterial>>,
    listener: Option<Arc<InviteListener>>,
    address: Option<String>,
    workspace: &WorkspaceId,
) -> ResponseBody {
    let (Some(auth), Some(invitation)) = (auth, invitation) else {
        return super::error(UNSUPPORTED);
    };
    match issue(&auth, &invitation, address.as_deref(), workspace) {
        Ok((url, expires_at)) => {
            if let Some(listener) = &listener {
                // 外部待受は token の期限まで、または使用後に閉じる。
                listener.arm_until(expires_at);
            }
            ResponseBody::HostInvite(HostInviteResponse { url, expires_at })
        }
        Err(failure) => {
            // 組めない URL のために開いた待受を残さない。
            if let Some(listener) = &listener {
                listener.withdraw();
            }
            super::error(failure.error_code())
        }
    }
}

/// 招待の URL と token の期限を作る。待受の寿命は呼び出し側が決める。
fn issue(
    auth: &SharedRemoteAuth,
    invitation: &InvitationMaterial,
    address: Option<&str>,
    workspace: &WorkspaceId,
) -> Result<(String, u64), InviteFailure> {
    // 組めない URL のために token を発行しない。発行済みの token は期限まで保留枠に残る。
    let address = invitation
        .resolve_address(address)
        .map_err(|error| match error {
            InviteUrlError::NotListening => InviteFailure::NotListening,
            InviteUrlError::UnknownAddress => InviteFailure::UnknownAddress,
        })?;
    let mut auth = auth.lock().map_err(|_| InviteFailure::Unavailable)?;
    let token = auth
        .begin_user_session_pairing(workspace.clone())
        .map_err(|_| InviteFailure::Unavailable)?;
    let expires_at = auth
        .pairing_expires_at(&token)
        .ok_or(InviteFailure::Unavailable)?;
    // 接続先は確定済みなので、ここでの失敗は材料の不整合として扱う。
    let url = invitation
        .invite_url(Some(&address.to_string()), &token)
        .map_err(|_| InviteFailure::Unavailable)?;
    Ok((url, expires_at))
}

/// 招待を組めない理由。
enum InviteFailure {
    /// 案内できる接続先が無い。
    NotListening,
    /// 候補に無い接続先を指定された。
    UnknownAddress,
    /// 認証か材料が使えない。
    Unavailable,
}

impl InviteFailure {
    fn error_code(&self) -> &'static str {
        match self {
            Self::NotListening | Self::Unavailable => INTERNAL,
            Self::UnknownAddress => INVALID_REQUEST,
        }
    }
}

/// 案内できる接続先を推奨順で返す。
pub(super) fn addresses(invitation: Option<Arc<InvitationMaterial>>) -> ResponseBody {
    let Some(invitation) = invitation else {
        return super::error(UNSUPPORTED);
    };
    let Some(addresses) = invitation.addresses() else {
        return super::error(INTERNAL);
    };
    ResponseBody::HostAddressList(HostAddressListResponse {
        addresses: addresses.iter().map(ToString::to_string).collect(),
    })
}
