//! JSON-RPC 2.0 のエンベロープ。
//!
//! 拡張プロセスとは stdin/stdout を 1 行 1 メッセージとして使う。1 行に 2 つ以上の
//! メッセージを詰めると行の切り出しと順序の双方が曖昧になるため受け付けない。
//! また、行の先頭が `{` でないもの（拡張の標準出力への printf など）も
//! [`RpcMessage::parse_line`] が拒否し、無言の取りこぼしを作らない。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 1 行の上限。読み手はここで切ってから deserialize する。
pub const MAX_LINE_BYTES: usize = 1024 * 1024;

/// JSON-RPC 2.0 の版。
pub const JSONRPC_VERSION: &str = "2.0";

/// JSON-RPC 標準のエラーコード。
pub const PARSE_ERROR: i32 = -32700;
pub const INVALID_REQUEST: i32 = -32600;
pub const METHOD_NOT_FOUND: i32 = -32601;
pub const INVALID_PARAMS: i32 = -32602;
pub const INTERNAL_ERROR: i32 = -32603;

/// 1 つのメッセージを識別する値。JSON-RPC は null を許すが、応答の対応付けが
/// できなくなるため null は受け付けない。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RpcId {
    Number(i64),
    String(String),
}

impl RpcId {
    /// 文字列 ID の長さ上限。Host 側の対応表の key にそのまま使える範囲に限る。
    pub const MAX_BYTES: usize = 128;

    fn validate(&self) -> Result<(), RpcError> {
        match self {
            Self::Number(_) => Ok(()),
            Self::String(value) if !value.is_empty() && value.len() <= Self::MAX_BYTES => Ok(()),
            Self::String(_) => Err(RpcError::new(INVALID_REQUEST, "invalid request id")),
        }
    }
}

/// エラー応答。`data` は利用者向けの説明ではなく、機械可読な詳細だけを運ぶ。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(code: i32, message: impl Into<String>, data: Value) -> Self {
        Self {
            code,
            message: message.into(),
            data: Some(data),
        }
    }
}

/// 応答を要求する呼び出し。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpcRequest {
    pub jsonrpc: String,
    pub id: RpcId,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl RpcRequest {
    pub fn new(id: RpcId, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            method: method.into(),
            params,
        }
    }
}

/// 応答を要求しない通知。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpcNotification {
    pub jsonrpc: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl RpcNotification {
    pub fn new(method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            method: method.into(),
            params,
        }
    }
}

/// `result` と `error` のどちらか一方だけを持つ応答。両方も両方無しも不正。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: RpcId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl RpcResponse {
    pub fn ok(id: RpcId, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: RpcId, error: RpcError) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            result: None,
            error: Some(error),
        }
    }

    fn validate(&self) -> Result<(), RpcError> {
        self.id.validate()?;
        if self.result.is_some() == self.error.is_some() {
            return Err(RpcError::new(
                INVALID_REQUEST,
                "response must carry exactly one of result or error",
            ));
        }
        Ok(())
    }
}

/// 1 行で運ぶメッセージ。
#[derive(Clone, Debug, PartialEq)]
pub enum RpcMessage {
    Request(RpcRequest),
    Notification(RpcNotification),
    Response(RpcResponse),
}

impl RpcMessage {
    pub fn request(request: RpcRequest) -> Self {
        Self::Request(request)
    }

    pub fn ok(id: RpcId, result: Value) -> Self {
        Self::Response(RpcResponse::ok(id, result))
    }

    pub fn err(id: RpcId, error: RpcError) -> Self {
        Self::Response(RpcResponse::err(id, error))
    }

    /// 応答を待つメッセージの ID。通知と応答は `None`。
    pub fn request_id(&self) -> Option<&RpcId> {
        match self {
            Self::Request(request) => Some(&request.id),
            Self::Response(response) => Some(&response.id),
            Self::Notification(_) => None,
        }
    }

    /// メソッド名。応答は `None`。
    pub fn method(&self) -> Option<&str> {
        match self {
            Self::Request(request) => Some(&request.method),
            Self::Notification(notification) => Some(&notification.method),
            Self::Response(_) => None,
        }
    }

    /// 1 行を読む。改行は末尾の 1 つだけ許し、行中には含めない。
    pub fn parse_line(line: &[u8]) -> Result<Self, RpcError> {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() || line.len() > MAX_LINE_BYTES {
            return Err(RpcError::new(PARSE_ERROR, "invalid message length"));
        }
        if line.contains(&b'\n') || line.contains(&b'\r') {
            return Err(RpcError::new(
                PARSE_ERROR,
                "one line must carry exactly one message",
            ));
        }
        Self::parse(line)
    }

    fn parse(line: &[u8]) -> Result<Self, RpcError> {
        let value: Value = serde_json::from_slice(line)
            .map_err(|_| RpcError::new(PARSE_ERROR, "message is not valid JSON"))?;
        let Value::Object(object) = &value else {
            return Err(RpcError::new(
                INVALID_REQUEST,
                "message must be a JSON object",
            ));
        };
        if object.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION) {
            return Err(RpcError::new(INVALID_REQUEST, "jsonrpc must be \"2.0\""));
        }
        let message = match (object.contains_key("method"), object.contains_key("id")) {
            (true, true) => {
                let request: RpcRequest = serde_json::from_value(value)
                    .map_err(|_| RpcError::new(INVALID_REQUEST, "invalid request"))?;
                request.id.validate()?;
                Self::Request(request)
            }
            (true, false) => Self::Notification(
                serde_json::from_value(value)
                    .map_err(|_| RpcError::new(INVALID_REQUEST, "invalid notification"))?,
            ),
            (false, _) => {
                let response: RpcResponse = serde_json::from_value(value)
                    .map_err(|_| RpcError::new(INVALID_REQUEST, "invalid response"))?;
                response.validate()?;
                Self::Response(response)
            }
        };
        Ok(message)
    }

    /// 1 行に符号化する。改行を含む payload は serde が escape するため、
    /// 結果が複数行になることはない。
    pub fn encode_line(&self) -> Result<Vec<u8>, RpcError> {
        let mut bytes = match self {
            Self::Request(request) => serde_json::to_vec(request),
            Self::Notification(notification) => serde_json::to_vec(notification),
            Self::Response(response) => serde_json::to_vec(response),
        }
        .map_err(|_| RpcError::new(INTERNAL_ERROR, "message cannot be encoded"))?;
        if bytes.len() >= MAX_LINE_BYTES {
            return Err(RpcError::new(INTERNAL_ERROR, "message is too large"));
        }
        bytes.push(b'\n');
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_and_response_round_trip_through_one_line() {
        let request = RpcMessage::request(RpcRequest::new(
            RpcId::Number(1),
            "sf.target.list",
            Some(json!({})),
        ));
        let line = request.encode_line().unwrap();
        assert_eq!(line.iter().filter(|byte| **byte == b'\n').count(), 1);
        assert_eq!(RpcMessage::parse_line(&line).unwrap(), request);
        assert_eq!(request.method(), Some("sf.target.list"));
        assert_eq!(request.request_id(), Some(&RpcId::Number(1)));

        let response = RpcMessage::ok(RpcId::String("call-1".into()), json!({ "targets": [] }));
        let line = response.encode_line().unwrap();
        assert_eq!(RpcMessage::parse_line(&line).unwrap(), response);
    }

    #[test]
    fn notifications_have_no_request_id() {
        let notification = RpcMessage::Notification(RpcNotification::new("sf.target.output", None));
        let line = notification.encode_line().unwrap();
        let parsed = RpcMessage::parse_line(&line).unwrap();
        assert_eq!(parsed, notification);
        assert!(parsed.request_id().is_none());
        assert_eq!(parsed.method(), Some("sf.target.output"));
    }

    /// 1 行 1 メッセージが v2 の前提。行中に改行を残したまま通すと、
    /// 読み手は 2 つのメッセージのうち片方を捨てることになる。
    #[test]
    fn a_line_with_an_inner_newline_is_rejected() {
        let bytes = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"sf.target.list\"}\n{\"jsonrpc\":\"2.0\",\"method\":\"x\"}\n";
        let error = RpcMessage::parse_line(bytes).unwrap_err();
        assert_eq!(error.code, PARSE_ERROR);
    }

    #[test]
    fn jsonrpc_version_must_be_two() {
        let bytes = br#"{"jsonrpc":"1.0","id":1,"method":"sf.target.list"}"#;
        assert_eq!(
            RpcMessage::parse_line(bytes).unwrap_err().code,
            INVALID_REQUEST
        );
    }

    #[test]
    fn responses_must_carry_exactly_one_of_result_and_error() {
        let both = br#"{"jsonrpc":"2.0","id":1,"result":{},"error":{"code":-32601,"message":"x"}}"#;
        assert_eq!(
            RpcMessage::parse_line(both).unwrap_err().code,
            INVALID_REQUEST
        );
        let neither = br#"{"jsonrpc":"2.0","id":1}"#;
        assert_eq!(
            RpcMessage::parse_line(neither).unwrap_err().code,
            INVALID_REQUEST
        );
    }

    #[test]
    fn null_and_empty_ids_are_rejected() {
        let null_id = br#"{"jsonrpc":"2.0","id":null,"method":"sf.target.list"}"#;
        assert!(RpcMessage::parse_line(null_id).is_err());
        let empty_id = br#"{"jsonrpc":"2.0","id":"","method":"sf.target.list"}"#;
        assert!(RpcMessage::parse_line(empty_id).is_err());
        assert!(
            RpcId::String("x".repeat(RpcId::MAX_BYTES + 1))
                .validate()
                .is_err()
        );
    }

    /// 拡張が printf などで標準出力へ書いた行は JSON-RPC ではない。読み飛ばすと
    /// 対応付けがずれるため、明示的に parse error として扱う。
    #[test]
    fn non_json_output_is_a_parse_error() {
        assert_eq!(
            RpcMessage::parse_line(b"loading extension...\n")
                .unwrap_err()
                .code,
            PARSE_ERROR
        );
        assert_eq!(RpcMessage::parse_line(b"\n").unwrap_err().code, PARSE_ERROR);
        assert_eq!(
            RpcMessage::parse_line(b"[]").unwrap_err().code,
            INVALID_REQUEST
        );
    }

    #[test]
    fn oversized_lines_are_rejected_before_parsing() {
        let mut bytes = vec![b' '; MAX_LINE_BYTES + 1];
        bytes.push(b'\n');
        assert_eq!(
            RpcMessage::parse_line(&bytes).unwrap_err().code,
            PARSE_ERROR
        );
    }

    #[test]
    fn crlf_terminated_lines_are_accepted() {
        let bytes = b"{\"jsonrpc\":\"2.0\",\"method\":\"sf.target.changed\"}\r\n";
        assert!(RpcMessage::parse_line(bytes).is_ok());
    }
}
