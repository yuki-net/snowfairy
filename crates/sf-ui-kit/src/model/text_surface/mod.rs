//! テキスト編集面の描画に依存しない型。行幅の見積もりと IME の置換範囲の計算。

mod input_edit;
mod line_widths;

pub use input_edit::{EditorInputKind, InputEdit};
pub use line_widths::LineWidths;
