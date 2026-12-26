//! Roff cleanup applied to model output.

use unicode_width::UnicodeWidthChar;

const PARAGRAPH_MACROS: &[&str] = &[".P", ".PP", ".LP", ".TP", ".IP", ".HP", ".RS", ".SH", ".SS"];

const MAX_LINE_WIDTH: usize = 76;

fn display_width(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(1)).sum()
}

fn is_control_line(line: &str) -> bool {
    line.trim_start().starts_with(['.', '\''])
}

fn is_macro_with_boundary(trimmed: &str, name: &str) -> bool {
    trimmed == name || (trimmed.starts_with(name) && trimmed[name.len()..].starts_with([' ', '\t']))
}

fn is_paragraph_macro(line: &str) -> bool {
    let trimmed = line.trim();
    PARAGRAPH_MACROS
        .iter()
        .any(|&macro_name| is_macro_with_boundary(trimmed, macro_name))
}

fn is_tag_next_line_macro(line: &str) -> bool {
    let trimmed = line.trim();
    is_macro_with_boundary(trimmed, ".TP")
        || is_macro_with_boundary(trimmed, ".HP")
        || trimmed == ".IP"
}

fn is_na_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == ".na" || trimmed == ".ad l"
}

fn is_th_line(line: &str) -> bool {
    is_macro_with_boundary(line.trim(), ".TH")
}

fn contains_unbreakable_roff_escape(line: &str) -> bool {
    line.contains("\\X")
}

fn is_cjk_break_char(c: char) -> bool {
    matches!(
        c,
        '。' | '，' | '、' | '；' | '：' | '》' | '」' | '』' | '】' | '！' | '？' | '．' | '％'
    )
}

pub fn insert_no_adjust(roff: &str) -> String {
    let lines: Vec<&str> = roff.lines().collect();
    let mut result = String::with_capacity(roff.len() + 256);
    let mut th_seen = false;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        if !th_seen && is_th_line(line) {
            th_seen = true;
            result.push_str(line);
            result.push('\n');
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                result.push_str(".na\n");
            }
            i += 1;
            continue;
        }

        if is_paragraph_macro(line) {
            if is_tag_next_line_macro(line) {
                // The tag comes from the next input line. Directives before the
                // tag have no effect because the tag trap restores adjustment.
                let mut j = i + 1;
                while j < lines.len() && is_na_line(lines[j]) {
                    j += 1;
                }
                if j < lines.len() {
                    result.push_str(line);
                    result.push('\n');
                    result.push_str(lines[j]);
                    result.push('\n');
                    if j + 1 >= lines.len() || !is_na_line(lines[j + 1]) {
                        result.push_str(".na\n");
                    }
                    i = j + 1;
                    continue;
                }
            }

            result.push_str(line);
            result.push('\n');
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                result.push_str(".na\n");
            }
            i += 1;
            continue;
        }

        result.push_str(line);
        result.push('\n');
        i += 1;
    }

    result
}

pub fn break_long_cjk_lines(roff: &str) -> String {
    let mut result = String::with_capacity(roff.len() + roff.len() / 10);

    for line in roff.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || is_control_line(line) || contains_unbreakable_roff_escape(line) {
            result.push_str(line);
            result.push('\n');
            continue;
        }

        if display_width(line) <= MAX_LINE_WIDTH {
            result.push_str(line);
            result.push('\n');
            continue;
        }

        let mut out_line = String::new();
        let mut out_width = 0usize;
        let mut last_break_byte = 0usize;

        for ch in line.chars() {
            out_width += ch.width().unwrap_or(1);
            out_line.push(ch);

            if ch == ' ' || is_cjk_break_char(ch) {
                last_break_byte = out_line.len();
            }

            if out_width > MAX_LINE_WIDTH && last_break_byte > 0 {
                let kept = out_line[..last_break_byte].trim_end().to_string();
                let rest = out_line[last_break_byte..].to_string();
                if !kept.is_empty() {
                    result.push_str(&kept);
                    result.push('\n');
                }
                out_line = rest;
                out_width = display_width(&out_line);
                last_break_byte = 0;

                let mut byte_pos = 0usize;
                for rc in out_line.chars() {
                    if rc == ' ' || is_cjk_break_char(rc) {
                        last_break_byte = byte_pos + rc.len_utf8();
                    }
                    byte_pos += rc.len_utf8();
                }
            } else if out_width > MAX_LINE_WIDTH {
                let break_byte = out_line.len() - ch.len_utf8();
                if break_byte > 0 {
                    let kept = out_line[..break_byte].trim_end().to_string();
                    let rest = out_line[break_byte..].to_string();
                    if !kept.is_empty() {
                        result.push_str(&kept);
                        result.push('\n');
                    }
                    out_line = rest;
                    out_width = display_width(&out_line);
                    last_break_byte = 0;
                }
            }
        }

        if !out_line.is_empty() {
            result.push_str(out_line.trim_end());
            result.push('\n');
        }
    }

    result
}

pub fn normalize_text_spaces(roff: &str) -> String {
    let mut result = String::with_capacity(roff.len());

    for line in roff.split_inclusive('\n') {
        let (content, has_nl) = match line.strip_suffix('\n') {
            Some(content) => (content, true),
            None => (line, false),
        };
        let trimmed = content.trim();

        if trimmed.is_empty() || is_control_line(content) {
            result.push_str(line);
            continue;
        }

        let leading_len = content.len() - content.trim_start().len();
        let body = content[leading_len..].trim_end();
        let mut collapsed = String::with_capacity(content.len());
        collapsed.push_str(&content[..leading_len]);
        let mut pending_space = false;
        for ch in body.chars() {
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

pub fn strip_markdown_code_blocks(content: &str) -> String {
    let trimmed = content.trim();

    if let (true, Some(nl)) = (trimmed.starts_with("```"), trimmed.find('\n'))
        && trimmed.ends_with("```")
    {
        let code = &trimmed[nl + 1..trimmed.len() - 3];
        return code.trim().to_string();
    }

    if let Some(start_pos) = trimmed.find("```") {
        let after_ticks = &trimmed[start_pos..];
        if let Some(first_newline) = after_ticks.find('\n') {
            let code_start = start_pos + first_newline + 1;
            let remaining = &trimmed[code_start..];
            if let Some(end_pos) = remaining.rfind("```") {
                return remaining[..end_pos].trim().to_string();
            }
        }
    }

    trimmed.to_string()
}

/// Apply the complete output cleanup pipeline.
pub fn finalize_roff(content: &str) -> String {
    let stripped = strip_markdown_code_blocks(content);
    let normalized = normalize_text_spaces(&stripped);
    let with_na = insert_no_adjust(&normalized);
    break_long_cjk_lines(&with_na)
}
