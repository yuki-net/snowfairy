mod inline;
mod parser;
mod render;

pub use inline::parse_inline;
pub use parser::{Inline, MarkdownBlock, TableAlign, parse_markdown};
pub use render::markdown_document;
