//! 招待の発行と、招待に載せられる接続先の列挙。

use crate::{InvitationMaterial, InviteUrlError};
use host_remote::SharedRemoteAuth;
use protocol_wire::*;
use std::sync::Arc;

/// 一回限りの招待を発行する。URL の組み立ては Host が行う。
pub(super) fn invite(
    auth: Option<SharedRemoteAuth>,
    invitation: Option<Arc<InvitationMaterial>>,
    address: Option<String>,
    workspace: &WorkspaceId,
) -> ResponseBody {
    let (Some(auth), Some(invitation)) = (auth, invitation) else {
        return super::error(UNSUPPORTED);
    };
    // 組めない URL のために token を発行しない。発行済みの token は期限まで保留枠に残る。
    let address = match invitation.resolve_address(address.as_deref()) {
        Ok(address) => address,
        Err(InviteUrlError::NotListening) => return super::error(INTERNAL),
        Err(InviteUrlError::UnknownAddress) => return super::error(INVALID_REQUEST),
    };
    let Ok(mut auth) = auth.lock() else {
        return super::error(INTERNAL);
    };
    let Ok(token) = auth.begin_user_session_pairing(workspace.clone()) else {
        return super::error(INTERNAL);
    };
    let Some(expires_at) = auth.pairing_expires_at(&token) else {
        return super::error(INTERNAL);
    };
    // 接続先は確定済みなので、ここでの失敗は材料の不整合として扱う。
    let Ok(url) = invitation.invite_url(Some(&address.to_string()), &token) else {
        return super::error(INTERNAL);
    };
    ResponseBody::HostInvite(HostInviteResponse { url, expires_at })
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
