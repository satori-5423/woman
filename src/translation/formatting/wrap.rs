use unicode_width::UnicodeWidthChar;

use super::roff::{
    is_cjk_break_char, is_cjk_char, is_control_line, protected_lines, trim_end_roff_whitespace,
};

// Leave room for man(7) default paragraph indentation at 80 columns.
const MAX_LINE_WIDTH: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnitKind {
    Text,
    Space,
    CjkBreak,
}

struct Unit<'a> {
    text: &'a str,
    width: usize,
    kind: UnitKind,
}

fn cjk_continuation(text: &str, next: &str) -> bool {
    let Some(last) = last_visible_char(text) else {
        return false;
    };
    let Some(first) = first_visible_char(next) else {
        return false;
    };
    is_cjk_break_char(last) || (is_cjk_char(last) && is_cjk_char(first))
}

fn protect_control_prefix(text: &str) -> String {
    let leading_len = text.len() - text.trim_start().len();
    let rest = &text[leading_len..];
    if rest.starts_with(['.', '\'']) {
        format!("{}\\&{}", &text[..leading_len], rest)
    } else {
        text.to_string()
    }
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

fn consume_n_chars(input: &str, count: usize) -> Option<usize> {
    let mut end = 0;
    let mut chars = input.chars();
    for _ in 0..count {
        let ch = chars.next()?;
        end += ch.len_utf8();
    }
    Some(end)
}

fn consume_escape_argument(after: &str, allow_sign: bool) -> usize {
    let mut rest = after;
    let mut consumed = 0;

    if allow_sign && (rest.starts_with('+') || rest.starts_with('-')) {
        consumed += 1;
        rest = &rest[1..];
    }

    let Some(first) = rest.chars().next() else {
        return consumed;
    };
    match first {
        '[' => {
            consumed
                + rest
                    .find(']')
                    .map(|position| position + 1)
                    .unwrap_or(rest.len())
        }
        '(' => consumed + 1 + consume_n_chars(&rest[1..], 2).unwrap_or(rest.len() - 1),
        _ => consumed + first.len_utf8(),
    }
}

fn roff_escape_length(input: &str) -> Option<usize> {
    let mut chars = input.char_indices();
    let (_, slash) = chars.next()?;
    if slash != '\\' {
        return None;
    }
    let (code_index, code) = chars.next()?;
    let after = &input[code_index + code.len_utf8()..];

    let consumed_after = match code {
        'A' | 'b' | 'B' | 'C' | 'D' | 'h' | 'H' | 'l' | 'L' | 'N' | 'o' | 'R' | 'V' | 'w' | 'X'
        | 'Z' => {
            let Some(delimiter) = after.chars().next() else {
                return Some(code_index + code.len_utf8());
            };
            let delimiter_len = delimiter.len_utf8();
            after[delimiter_len..]
                .find(delimiter)
                .map(|position| delimiter_len + position + delimiter_len)
                .unwrap_or(after.len())
        }
        'f' | '*' | 'n' | 'm' | 'M' | 'F' | 'Y' | 'g' | 'k' => {
            consume_escape_argument(after, false)
        }
        's' => consume_escape_argument(after, true),
        '(' => consume_n_chars(after, 2).unwrap_or(after.len()),
        '[' => after
            .find(']')
            .map(|position| position + 1)
            .unwrap_or(after.len()),
        _ => 0,
    };

    Some(code_index + code.len_utf8() + consumed_after)
}

fn escape_width(escape: &str) -> usize {
    match escape.chars().nth(1) {
        Some('e' | '-' | ' ' | '~' | '0' | '(' | '[' | 't') => 1,
        _ => 0,
    }
}

fn tokenize_line(line: &str) -> Vec<Unit<'_>> {
    let mut units = Vec::new();
    let mut index = 0;

    while index < line.len() {
        let rest = &line[index..];
        if rest.starts_with('\\') {
            let length = roff_escape_length(rest)
                .filter(|length| *length > 0 && *length <= rest.len())
                .unwrap_or_else(|| {
                    rest.chars()
                        .next()
                        .map(char::len_utf8)
                        .unwrap_or(rest.len())
                });
            let text = &rest[..length];
            units.push(Unit {
                text,
                width: escape_width(text),
                kind: UnitKind::Text,
            });
            index += length;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        let length = ch.len_utf8();
        let kind = if ch == ' ' {
            UnitKind::Space
        } else if is_cjk_break_char(ch) {
            UnitKind::CjkBreak
        } else {
            UnitKind::Text
        };
        units.push(Unit {
            text: &rest[..length],
            width: ch.width().unwrap_or(1),
            kind,
        });
        index += length;
    }

    units
}

fn unit_visible_char(unit: &Unit<'_>) -> Option<char> {
    unit.text.chars().next()
}

fn last_visible_char(text: &str) -> Option<char> {
    tokenize_line(trim_end_roff_whitespace(text))
        .into_iter()
        .rev()
        .find(|unit| unit.width > 0)
        .and_then(|unit| unit_visible_char(&unit))
}

fn first_visible_char(text: &str) -> Option<char> {
    tokenize_line(text.trim_start())
        .into_iter()
        .find(|unit| unit.width > 0)
        .and_then(|unit| unit_visible_char(&unit))
}

fn line_width(line: &str) -> usize {
    tokenize_line(line).iter().map(|unit| unit.width).sum()
}

fn join_units(units: &[Unit<'_>]) -> String {
    let mut output = String::new();
    for unit in units {
        output.push_str(unit.text);
    }
    output
}

fn split_long_line(line: &str) -> Vec<(String, bool)> {
    let units = tokenize_line(line);
    let mut segments = Vec::new();
    let mut start = 0usize;

    while start < units.len() {
        let mut width = 0usize;
        let mut last_break = None;
        let mut overflow = None;

        for (index, unit) in units.iter().enumerate().skip(start) {
            let next_width = width + unit.width;
            if next_width > MAX_LINE_WIDTH {
                overflow = Some(index);
                break;
            }
            width = next_width;
            if unit.kind != UnitKind::Text {
                last_break = Some((index + 1, unit.kind == UnitKind::CjkBreak));
            }
        }

        let Some(overflow) = overflow else {
            let joined = join_units(&units[start..]);
            let tail = trim_end_roff_whitespace(&joined).to_string();
            if !tail.is_empty() {
                segments.push((tail, false));
            }
            break;
        };

        if let Some((break_at, is_cjk)) = last_break {
            let joined = join_units(&units[start..break_at]);
            let kept = trim_end_roff_whitespace(&joined).to_string();
            if !kept.is_empty() {
                segments.push((kept, is_cjk));
            }
            start = break_at;
            continue;
        }

        if units[overflow].kind == UnitKind::Space {
            let joined = join_units(&units[start..overflow]);
            let kept = trim_end_roff_whitespace(&joined).to_string();
            if !kept.is_empty() {
                segments.push((kept, false));
            }
            start = overflow + 1;
            if start >= units.len() {
                break;
            }
            continue;
        }

        let mut break_at = overflow;
        if units[overflow].kind == UnitKind::CjkBreak && break_at > start + 1 {
            // Keep closing CJK punctuation with at least one preceding character.
            break_at -= 1;
        }
        if break_at == start {
            break_at += 1;
        }

        let joined = join_units(&units[start..break_at]);
        let kept = trim_end_roff_whitespace(&joined).to_string();
        if !kept.is_empty() {
            let next = &units[break_at];
            let no_space = kept.chars().next_back().is_some_and(is_cjk_char)
                && next.text.chars().next().is_some_and(is_cjk_char);
            segments.push((kept, no_space));
        }
        start = break_at;
    }

    segments
}

pub fn break_long_cjk_lines(roff: &str) -> String {
    let lines: Vec<&str> = roff.lines().collect();
    let protected = protected_lines(&lines);
    let mut result = String::with_capacity(roff.len() + roff.len() / 10);

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let plain = !trimmed.is_empty() && !is_control_line(line) && !protected[index];

        if !plain {
            push_line(&mut result, line, false);
            continue;
        }

        let next_plain = lines.get(index + 1).is_some_and(|next| {
            let next_trimmed = next.trim();
            !protected[index + 1] && !next_trimmed.is_empty() && !is_control_line(next)
        });

        if line_width(line) <= MAX_LINE_WIDTH {
            let no_space = next_plain && cjk_continuation(line, lines[index + 1]);
            push_line(&mut result, line, no_space);
            continue;
        }

        let mut segments = split_long_line(line);
        if let Some((last, no_space)) = segments.last_mut() {
            *no_space = next_plain && cjk_continuation(last, lines[index + 1]);
        }
        for (segment, no_space) in segments {
            let segment = protect_control_prefix(&segment);
            push_line(&mut result, &segment, no_space);
        }
    }

    result
}
