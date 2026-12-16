//! Desktop Client。bin（`snowfairy`）の起動と組み立て、保存層を持つ。統合テストは保存層を参照する。

mod adapter;
mod view;
mod wiring;

pub use adapter::persistence;
pub use wiring::startup::run;
