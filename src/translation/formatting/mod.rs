// Roff cleanup applied to model output.

mod markdown;
mod no_adjust;
mod roff;
mod spaces;
mod wrap;

pub use markdown::strip_markdown_code_blocks;
pub use no_adjust::insert_no_adjust;
pub use spaces::normalize_text_spaces;
pub use wrap::break_long_cjk_lines;

pub(crate) fn is_control_line(line: &str) -> bool {
    roff::is_control_line(line)
}

pub(crate) fn protected_lines(lines: &[&str]) -> Vec<bool> {
    roff::protected_lines(lines)
}

pub(crate) use roff::{split_roff_lines, trim_end_roff_whitespace};

pub(crate) fn is_macro_with_boundary(line: &str, name: &str) -> bool {
    roff::is_macro_with_boundary(line.trim(), name)
}

// Apply the complete output cleanup pipeline.
pub fn finalize_roff(content: &str) -> String {
    let normalized = normalize_text_spaces(content);
    let with_na = insert_no_adjust(&normalized);
    break_long_cjk_lines(&with_na)
}
