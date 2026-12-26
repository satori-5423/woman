//! Roff cleanup applied to model output.

mod markdown;
mod no_adjust;
mod roff;
mod spaces;
mod wrap;

pub use markdown::strip_markdown_code_blocks;
pub use no_adjust::insert_no_adjust;
pub use spaces::normalize_text_spaces;
pub use wrap::break_long_cjk_lines;

/// Apply the complete output cleanup pipeline.
pub fn finalize_roff(content: &str) -> String {
    let stripped = strip_markdown_code_blocks(content);
    let normalized = normalize_text_spaces(&stripped);
    let with_na = insert_no_adjust(&normalized);
    break_long_cjk_lines(&with_na)
}
