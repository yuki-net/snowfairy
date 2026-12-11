//! `.snowfairy` package の読み込み。正常系と、非互換・署名不正の package が読み込まれないことを
//! 確かめる。
//!
//! fixture の package は test 内で Ed25519 署名して作る。repository の署名鍵を持たない
//! ため、公開鍵 registry も test の鍵で作る。

#[path = "bundled/mod.rs"]
mod bundled;
#[path = "capabilities.rs"]
mod capabilities;
#[path = "catalog.rs"]
mod catalog;
#[path = "errors.rs"]
mod errors;
#[path = "external.rs"]
mod external;
#[path = "journal/mod.rs"]
mod journal;
#[path = "support.rs"]
mod support;
#[path = "verify/mod.rs"]
mod verify;
