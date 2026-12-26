use super::roff::{
    block_end, contains_unbreakable_roff_escape, is_control_line, is_macro_with_boundary,
    trim_end_roff_whitespace,
};

pub fn normalize_text_spaces(roff: &str) -> String {
    let mut result = String::with_capacity(roff.len());
    let mut protected_end: Option<&'static str> = None;

    for line in roff.split_inclusive('\n') {
        let (content, has_nl) = match line.strip_suffix('\n') {
            Some(content) => (content, true),
            None => (line, false),
        };
        let trimmed = content.trim();

        if let Some(close) = protected_end {
            result.push_str(line);
            if is_macro_with_boundary(trimmed, close) {
                protected_end = None;
            }
            continue;
        }
        if let Some(close) = block_end(trimmed) {
            protected_end = Some(close);
            result.push_str(line);
            continue;
        }

        if trimmed.is_empty()
            || is_control_line(content)
            || contains_unbreakable_roff_escape(content)
        {
            result.push_str(line);
            continue;
        }

        let leading_len = content.len() - content.trim_start().len();
        let body = trim_end_roff_whitespace(&content[leading_len..]);
        let mut collapsed = String::with_capacity(content.len());
        collapsed.push_str(&content[..leading_len]);
        let mut pending_space = false;
        let mut chars = body.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                collapsed.push(ch);
                pending_space = false;
                if let Some(next) = chars.next() {
                    collapsed.push(next);
                }
                continue;
            }
            if ch == ' ' || ch == '\t' {
                if !pending_space {
                    collapsed.push(' ');
                    pending_space = true;
                }
            } else {
                pending_space = false;
                collapsed.push(ch);
            }
        }
        result.push_str(&collapsed);
        if has_nl {
            result.push('\n');
        }
    }

    result
}
