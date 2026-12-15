//! Client が Host へ要求を送るための契約。

use sf_protocol::wire::{RequestBody, ResponseBody};

/// DesktopとWebがHostへ非同期要求を送るための共通境界。
/// futureの実行場所は各platformが決める。
pub trait AsyncHostConnection {
    fn request(
        &self,
        body: RequestBody,
    ) -> impl std::future::Future<Output = Result<ResponseBody, String>>;
}
