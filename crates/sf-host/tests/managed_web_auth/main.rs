//! managed Host の Web 向け認証（招待・ペアリング・端末失効）と、別プロセスの
//! Web ページからの直接接続を検証する。

#[path = "browser.rs"]
mod browser;
#[path = "pairing.rs"]
mod pairing;
#[path = "support.rs"]
mod support;
