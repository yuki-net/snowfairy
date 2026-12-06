use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

/// Host に接続する一回限りの招待を発行する。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInviteRequest {
    /// 招待に載せる接続先（`host:port`）。省略時は Host が推奨順の先頭を使う。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// 一回限りの招待。封筒（リンク）の組み立ては Host が行い、完成した URL だけを返す。
/// 認証情報はデバッグ出力へ含めない。
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInviteResponse {
    /// `snowfairy://connect?…`。一回限りのトークンを含む。
    pub url: String,
    /// トークンの期限（unix 秒）。
    pub expires_at: u64,
}

/// 招待に載せられる接続先の候補を列挙する。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAddressListRequest {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAddressListResponse {
    /// `host:port`。先頭が推奨で、bind アドレスは含めない。
    pub addresses: Vec<String>,
}

/// Host が認識している端末を列挙する。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDeviceListRequest {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDevice {
    pub id: String,
    pub client_id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub last_seen_at: u64,
    #[serde(default)]
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDeviceListResponse {
    pub devices: Vec<HostDevice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDeviceRevokeRequest {
    pub device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDeviceRevokeResponse {
    pub revoked: bool,
}

impl std::fmt::Debug for HostInviteResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostInviteResponse")
            .field("url", &"[REDACTED]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

impl Drop for HostInviteResponse {
    fn drop(&mut self) {
        self.url.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_url_is_not_in_debug_output() {
        let response = sample();
        assert!(!format!("{response:?}").contains("secret-token"));
        let encoded = serde_json::to_string(&response).unwrap();
        assert_eq!(
            serde_json::from_str::<HostInviteResponse>(&encoded).unwrap(),
            response
        );
    }

    #[test]
    fn invite_request_carries_an_optional_address() {
        let encoded = serde_json::to_string(&HostInviteRequest::default()).unwrap();
        assert_eq!(encoded, "{}");
        assert_eq!(
            serde_json::from_str::<HostInviteRequest>(&encoded).unwrap(),
            HostInviteRequest::default()
        );
        let request = HostInviteRequest {
            address: Some("100.64.1.23:4787".into()),
        };
        let encoded = serde_json::to_string(&request).unwrap();
        assert_eq!(encoded, r#"{"address":"100.64.1.23:4787"}"#);
        assert_eq!(
            serde_json::from_str::<HostInviteRequest>(&encoded).unwrap(),
            request
        );
    }

    fn sample() -> HostInviteResponse {
        HostInviteResponse {
            url: format!(
                "snowfairy://connect?host=100.64.1.23:4787&token=secret-token&sha256={}",
                "cd".repeat(32)
            ),
            expires_at: 1_700_000_000,
        }
    }

    #[test]
    fn address_list_round_trips() {
        let response = HostAddressListResponse {
            addresses: vec!["100.64.1.23:4787".into(), "127.0.0.1:4787".into()],
        };
        let encoded = serde_json::to_string(&response).unwrap();
        assert_eq!(
            serde_json::from_str::<HostAddressListResponse>(&encoded).unwrap(),
            response
        );
    }
}
