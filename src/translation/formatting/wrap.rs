use unicode_width::UnicodeWidthChar;

use super::roff::{
    contains_unbreakable_roff_escape, is_cjk_break_char, is_cjk_char, is_control_line,
    protected_lines,
};

const MAX_LINE_WIDTH: usize = 76;

fn display_width(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(1)).sum()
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
