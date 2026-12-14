use super::*;

/// 拡張プロセスの起動指定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionLaunch {
    /// 起動前に確定している拡張 ID。init の応答と一致しなければ接続しない。
    pub id: String,
    pub executable: PathBuf,
    pub args: Vec<String>,
}

impl ExtensionLaunch {
    pub fn new(id: impl Into<String>, executable: impl Into<PathBuf>) -> Self {
        Self {
            id: id.into(),
            executable: executable.into(),
            args: Vec::new(),
        }
    }

    pub fn with_args(mut self, args: impl IntoIterator<Item = String>) -> Self {
        self.args = args.into_iter().collect();
        self
    }
}

/// v2 拡張との接続で起きる失敗。
#[derive(Clone, Debug, PartialEq)]
pub enum LinkError {
    /// プロセスを起動できない。
    Spawn(String),
    /// stdio の読み書きが失敗した。
    Transport(String),
    /// 拡張が終了した、または接続が閉じた。
    Closed(String),
    /// 期限内に応答が無い。
    Timeout,
    /// 契約に反する応答（版の不一致、名前空間違反、未知の id など）。
    Protocol(String),
    /// 拡張が返したエラー応答。
    Call(RpcError),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(message) => write!(formatter, "extension cannot start: {message}"),
            Self::Transport(message) => write!(formatter, "extension transport failed: {message}"),
            Self::Closed(message) => write!(formatter, "extension closed: {message}"),
            Self::Timeout => formatter.write_str("extension did not answer in time"),
            Self::Protocol(message) => write!(formatter, "extension broke the contract: {message}"),
            Self::Call(error) => {
                write!(formatter, "extension returned an error: {}", error.message)
            }
        }
    }
}

impl std::error::Error for LinkError {}
