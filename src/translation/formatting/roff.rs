const PARAGRAPH_MACROS: &[&str] = &[".P", ".PP", ".LP", ".TP", ".IP", ".HP", ".RS", ".SH", ".SS"];

pub(super) fn is_control_line(line: &str) -> bool {
    line.trim_start().starts_with(['.', '\''])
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
    is_macro_with_boundary(trimmed, ".TP")
        || is_macro_with_boundary(trimmed, ".HP")
        || trimmed == ".IP"
}

pub(super) fn is_na_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == ".na" || trimmed == ".ad l"
}

pub(super) fn is_th_line(line: &str) -> bool {
    is_macro_with_boundary(line.trim(), ".TH")
}

pub(super) fn contains_unbreakable_roff_escape(line: &str) -> bool {
    line.contains("\\X")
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
