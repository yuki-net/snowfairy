//! Client の要求・接続が失敗する理由。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientError {
    Disconnected,
    TooManyRequests,
    CounterOverflow,
    Protocol,
    EventGap,
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Disconnected => "Hostに接続されていません",
            Self::TooManyRequests => "Hostへの未完了要求が上限に達しました",
            Self::CounterOverflow => "Clientの要求番号が上限に達しました",
            Self::Protocol => "Host応答が要求と一致しません",
            Self::EventGap => "Hostからのイベントが欠落しました",
        })
    }
}

impl std::error::Error for ClientError {}
