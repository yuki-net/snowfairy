use sf_protocol::wire::ServerMessage;

pub(crate) fn protocol_error(code: &str) -> ServerMessage {
    let code = sf_protocol::wire::ErrorCode::try_new(code)
        .expect("built-in protocol error code must be valid");
    ServerMessage::Error(sf_protocol::wire::ProtocolError::new(code))
}
