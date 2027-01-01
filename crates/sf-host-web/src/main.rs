//! ビルド済みの Web UI を配信する。`--build` では起動時に `npm run build` を1回実行し、`--watch` では変更のたびに Wasm を作り直してブラウザーを再読み込みさせる。
//! ページ配信だけを持ち、WebSocket の接続先はページの invite が持つ。

mod adapter;
mod model;
mod service;
mod wiring;

use model::options::Options;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match Options::parse(&arguments) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    wiring::server::run(options).await
}

#[cfg(test)]
mod tests;
