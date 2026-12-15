/// 認証の期限判定に使う時刻の境界。
pub trait Clock {
    fn now_unix_seconds(&self) -> u64;
}
