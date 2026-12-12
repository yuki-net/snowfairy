use super::*;

pub(super) fn negotiate(
    hello: &sf_protocol::wire::HelloRequest,
) -> Result<sf_protocol::wire::ProtocolVersion, sf_protocol::wire::VersionMismatch> {
    ProtocolRange::exact(CURRENT_PROTOCOL).negotiate(hello.protocol)
}

pub(super) fn internal_error() -> SessionReply {
    SessionReply {
        message: protocol_error(INTERNAL),
        close: true,
    }
}

pub(super) fn protocol_rejected() -> SessionReply {
    SessionReply {
        message: protocol_error(PROTOCOL_ERROR),
        close: true,
    }
}

pub(super) fn server_hello(
    protocol: sf_protocol::wire::ProtocolVersion,
    grant: &SessionGrant,
    auth: &SharedRemoteAuth,
) -> HelloResponse {
    let host = auth
        .lock()
        .map(|auth| (auth.host_id(), auth.host_name()))
        .unwrap_or_default();
    HelloResponse {
        protocol,
        session_id: grant.session_id().clone(),
        granted_capabilities: grant.capabilities().clone(),
        host_id: host.0,
        host_name: host.1,
        workspace_id: Some(grant.workspace_id().clone()),
    }
}

pub(super) fn authentication_rejected() -> SessionReply {
    SessionReply {
        message: protocol_error(UNAUTHORIZED),
        close: true,
    }
}

pub(super) fn authentication_failure(error: AuthError) -> SessionReply {
    let code = match error {
        AuthError::CredentialExpired => CREDENTIAL_EXPIRED,
        AuthError::WorkspaceMismatch => WORKSPACE_MISMATCH,
        AuthError::WorkspaceUnavailable => WORKSPACE_UNAVAILABLE,
        AuthError::HostMismatch => HOST_MISMATCH,
        _ => UNAUTHORIZED,
    };
    SessionReply {
        message: protocol_error(code),
        close: true,
    }
}

pub(super) fn access_rejected(request: &RequestEnvelope, error: AccessError) -> SessionReply {
    let (code, close) = match error {
        AccessError::Authentication(_) => (UNAUTHORIZED, true),
        AccessError::Authorization(_) => (FORBIDDEN, false),
    };
    SessionReply {
        message: ServerMessage::Response(error_response(request, code)),
        close,
    }
}

pub(super) fn error_response(request: &RequestEnvelope, code: &str) -> ResponseEnvelope {
    ResponseEnvelope {
        request_id: request.request_id.clone(),
        body: ResponseBody::Error(ProtocolError::new(
            ErrorCode::try_new(code).expect("built-in protocol error code must be valid"),
        )),
    }
}
