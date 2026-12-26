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

const PROTECTED_BLOCKS: &[(&str, &str)] = &[
    (".TS", ".TE"),
    (".nf", ".fi"),
    (".EX", ".EE"),
    (".EQ", ".EN"),
];

fn is_cjk_break_char(c: char) -> bool {
    matches!(
        c,
        '。' | '，' | '、' | '；' | '：' | '》' | '」' | '』' | '】' | '！' | '？' | '．' | '％'
    )
}

fn is_cjk_char(c: char) -> bool {
    matches!(
        c as u32,
        0x2E80..=0x2FFF
            | 0x3000..=0x303F
            | 0x3040..=0x30FF
            | 0x3100..=0x312F
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
    )
}

fn block_end(trimmed: &str) -> Option<&'static str> {
    PROTECTED_BLOCKS
        .iter()
        .find(|(open, _)| is_macro_with_boundary(trimmed, open))
        .map(|(_, close)| *close)
}

fn protected_lines(lines: &[&str]) -> Vec<bool> {
    let mut protected = vec![false; lines.len()];
    let mut end_macro: Option<&'static str> = None;

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if let Some(close) = end_macro {
            protected[index] = true;
            if is_macro_with_boundary(trimmed, close) {
                end_macro = None;
            }
        } else if let Some(close) = block_end(trimmed) {
            protected[index] = true;
            end_macro = Some(close);
        }
    }

    protected
}

fn cjk_continuation(text: &str, next: &str) -> bool {
    let Some(last) = text.chars().next_back() else {
        return false;
    };
    let Some(first) = next.trim_start().chars().next() else {
        return false;
    };
    is_cjk_break_char(last) || (is_cjk_char(last) && is_cjk_char(first))
}

fn push_line(result: &mut String, text: &str, no_space_after: bool) {
    result.push_str(text);
    if no_space_after && !text.ends_with("\\c") {
        if !text.ends_with("\\:") {
            result.push_str("\\:");
        }
        result.push_str("\\c");
    }
    result.push('\n');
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

fn split_long_line(line: &str) -> Vec<(String, bool)> {
    let mut segments = Vec::new();
    let mut out_line = String::new();
    let mut out_width = 0usize;
    let mut last_break_byte = 0usize;
    let mut last_break_is_cjk = false;

    for ch in line.chars() {
        out_width += ch.width().unwrap_or(1);
        out_line.push(ch);

        if ch == ' ' || is_cjk_break_char(ch) {
            last_break_byte = out_line.len();
            last_break_is_cjk = is_cjk_break_char(ch);
        }

        if out_width > MAX_LINE_WIDTH && last_break_byte > 0 {
            let kept = out_line[..last_break_byte].trim_end().to_string();
            let rest = out_line[last_break_byte..].to_string();
            if !kept.is_empty() {
                segments.push((kept, last_break_is_cjk));
            }
            out_line = rest;
            out_width = display_width(&out_line);
            last_break_byte = 0;
            last_break_is_cjk = false;

            let mut byte_pos = 0usize;
            for rc in out_line.chars() {
                if rc == ' ' || is_cjk_break_char(rc) {
                    last_break_byte = byte_pos + rc.len_utf8();
                    last_break_is_cjk = is_cjk_break_char(rc);
                }
                byte_pos += rc.len_utf8();
            }
        } else if out_width > MAX_LINE_WIDTH {
            let break_byte = out_line.len() - ch.len_utf8();
            if break_byte > 0 {
                let kept = out_line[..break_byte].trim_end().to_string();
                let rest = out_line[break_byte..].to_string();
                if !kept.is_empty() {
                    let no_space = kept.chars().next_back().is_some_and(is_cjk_char)
                        && rest.trim_start().chars().next().is_some_and(is_cjk_char);
                    segments.push((kept, no_space));
                }
                out_line = rest;
                out_width = display_width(&out_line);
                last_break_byte = 0;
                last_break_is_cjk = false;
            }
        }
    }

    if !out_line.is_empty() {
        segments.push((out_line.trim_end().to_string(), false));
    }
    segments
}

pub fn break_long_cjk_lines(roff: &str) -> String {
    let lines: Vec<&str> = roff.lines().collect();
    let protected = protected_lines(&lines);
    let mut result = String::with_capacity(roff.len() + roff.len() / 10);

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let plain = !trimmed.is_empty()
            && !is_control_line(line)
            && !contains_unbreakable_roff_escape(line)
            && !protected[index];

        if !plain {
            push_line(&mut result, line, false);
            continue;
        }

        let next_plain = lines.get(index + 1).is_some_and(|next| {
            let next_trimmed = next.trim();
            !protected[index + 1]
                && !next_trimmed.is_empty()
                && !is_control_line(next)
                && !contains_unbreakable_roff_escape(next)
        });

        if display_width(line) <= MAX_LINE_WIDTH {
            let no_space = next_plain && cjk_continuation(line, lines[index + 1]);
            push_line(&mut result, line, no_space);
            continue;
        }

        let mut segments = split_long_line(line);
        if let (Some((last, no_space)), Some(next)) = (segments.last_mut(), lines.get(index + 1))
            && next_plain
        {
            *no_space = cjk_continuation(last, next);
        }
        for (segment, no_space) in segments {
            push_line(&mut result, &segment, no_space);
        }
    }

    result
}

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
