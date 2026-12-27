const PARAGRAPH_MACROS: &[&str] = &[
    ".P", ".PP", ".LP", ".TP", ".TQ", ".IP", ".HP", ".RS", ".SH", ".SS",
];

pub(super) fn is_control_line(line: &str) -> bool {
    line.trim_start().starts_with(['.', '\''])
}

// Split source lines while retaining their original line endings.
pub(crate) fn split_roff_lines(roff: &str) -> Vec<(&str, &'static str)> {
    let mut lines = Vec::new();
    for part in roff.split_inclusive('\n') {
        if let Some(text) = part.strip_suffix("\r\n") {
            lines.push((text, "\r\n"));
        } else if let Some(text) = part.strip_suffix('\n') {
            lines.push((text, "\n"));
        } else {
            lines.push((part, ""));
        }
    }
    lines
}

// Trim trailing whitespace without trimming whitespace that is part of a roff
// escape such as `\ ` (escaped space).
pub(crate) fn trim_end_roff_whitespace(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut end = text.len();

    while end > 0 {
        let ch = text[..end].chars().next_back().unwrap();
        if !ch.is_whitespace() {
            break;
        }
        let start = end - ch.len_utf8();
        let mut slash_count = 0;
        let mut index = start;
        while index > 0 && bytes[index - 1] == b'\\' {
            slash_count += 1;
            index -= 1;
        }
        if slash_count % 2 == 1 {
            break;
        }
        end = start;
    }

    &text[..end]
}

pub(super) fn is_macro_with_boundary(trimmed: &str, name: &str) -> bool {
    trimmed == name || (trimmed.starts_with(name) && trimmed[name.len()..].starts_with([' ', '\t']))
}

pub(super) fn is_paragraph_macro(line: &str) -> bool {
    let trimmed = line.trim();
    PARAGRAPH_MACROS
        .iter()
        .any(|&macro_name| is_macro_with_boundary(trimmed, macro_name))
}

pub(super) fn is_tag_next_line_macro(line: &str) -> bool {
    let trimmed = line.trim();
    is_macro_with_boundary(trimmed, ".TP") || is_macro_with_boundary(trimmed, ".TQ")
}

pub(super) fn is_na_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == ".na" || trimmed == ".ad l"
}

pub(super) fn is_th_line(line: &str) -> bool {
    is_macro_with_boundary(line.trim(), ".TH")
}

const DELIMITED_ESCAPES: &[char] = &[
    'A', 'b', 'B', 'C', 'D', 'h', 'H', 'l', 'L', 'N', 'o', 'R', 'V', 'w', 'X', 'Z',
];

// Return whether a line contains an escape whose internal whitespace or
// argument layout must not be changed by text cleanup or wrapping.
pub(super) fn contains_unbreakable_roff_escape(line: &str) -> bool {
    let mut index = 0;

    while index < line.len() {
        let rest = &line[index..];
        if let Some(after_slash) = rest.strip_prefix('\\') {
            let mut chars = after_slash.chars();
            if let Some(code) = chars.next() {
                let code_len = code.len_utf8();
                if code == 'X' {
                    return true;
                }
                if DELIMITED_ESCAPES.contains(&code) {
                    let after_code = &after_slash[code_len..];
                    let Some(delimiter) = after_code.chars().next() else {
                        return true;
                    };
                    let delimiter_len = delimiter.len_utf8();
                    let after_delimiter = &after_code[delimiter_len..];
                    let Some(relative_end) = after_delimiter.find(delimiter) else {
                        return true;
                    };
                    let argument = &after_delimiter[..relative_end];
                    if matches!(delimiter, ' ' | '\t')
                        || argument.chars().any(|ch| matches!(ch, ' ' | '\t'))
                    {
                        return true;
                    }
                    index += 1 + code_len + delimiter_len + relative_end + delimiter_len;
                    continue;
                }
                index += 1 + code_len;
                continue;
            }
        }

        let ch = rest.chars().next().unwrap();
        index += ch.len_utf8();
    }

    false
}

const PROTECTED_BLOCKS: &[(&str, &str)] = &[
    (".TS", ".TE"),
    (".nf", ".fi"),
    (".EX", ".EE"),
    (".EQ", ".EN"),
];

pub(super) fn is_cjk_break_char(c: char) -> bool {
    matches!(
        c,
        '。' | '，' | '、' | '；' | '：' | '》' | '」' | '』' | '】' | '！' | '？' | '．' | '％'
    )
}

pub(super) fn is_cjk_char(c: char) -> bool {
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

pub(super) fn block_end(trimmed: &str) -> Option<&'static str> {
    PROTECTED_BLOCKS
        .iter()
        .find(|(open, _)| is_macro_with_boundary(trimmed, open))
        .map(|(_, close)| *close)
}

pub(super) fn protected_lines(lines: &[&str]) -> Vec<bool> {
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
