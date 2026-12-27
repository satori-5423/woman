use std::collections::HashSet;

use super::roff::{
    is_na_line, is_paragraph_macro, is_tag_next_line_macro, is_th_line, protected_lines,
    split_roff_lines,
};

fn append_na(result: &mut Vec<(&str, &'static str)>, default_eol: &'static str) {
    if let Some(last) = result.last_mut() {
        if last.1.is_empty() {
            last.1 = default_eol;
            result.push((".na", ""));
        } else {
            let eol = last.1;
            result.push((".na", eol));
        }
    } else {
        result.push((".na", default_eol));
    }
}

fn definition(trimmed: &str) -> Option<(&str, String)> {
    let rest = trimmed
        .strip_prefix(".de1")
        .or_else(|| trimmed.strip_prefix(".de"))?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut fields = rest.split_whitespace();
    let name = fields.next()?;
    let end = match fields.next() {
        Some(end) if end.starts_with('.') => end.to_string(),
        Some(end) => format!(".{}", end),
        None => "..".to_string(),
    };
    Some((name, end))
}

fn macro_request_at(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix(['.', '\''])?;
    let name_end = rest.find([' ', '\t']).unwrap_or(rest.len());
    (name_end > 0).then_some(&rest[..name_end])
}

fn line_invokes_paragraph_request(line: &str, custom: &HashSet<String>) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with(".\\\"") || trimmed.starts_with("'\\\"") {
        return false;
    }
    for (index, ch) in trimmed.char_indices() {
        if ch != '.' && ch != '\'' {
            continue;
        }
        if index > 0
            && !trimmed[..index]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
        {
            continue;
        }
        let Some(name) = macro_request_at(&trimmed[index..]) else {
            continue;
        };
        let candidate = format!(".{}", name);
        if is_paragraph_macro(&candidate) || custom.contains(&candidate) {
            return true;
        }
    }
    false
}

fn custom_paragraph_macros(lines: &[&str], protected: &[bool]) -> (HashSet<String>, Vec<bool>) {
    let mut definitions = Vec::new();
    let mut definition_lines = vec![false; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        if protected[index] {
            index += 1;
            continue;
        }
        if let Some((name, end)) = definition(lines[index].trim()) {
            let start = index;
            let mut body = Vec::new();
            index += 1;
            while index < lines.len() && lines[index].trim() != end.as_str() {
                if !protected[index] {
                    body.push(lines[index].trim().to_string());
                }
                index += 1;
            }
            if index < lines.len() {
                index += 1;
            }
            for definition_line in &mut definition_lines[start..index] {
                *definition_line = true;
            }
            definitions.push((format!(".{}", name), body));
            continue;
        }
        index += 1;
    }

    let mut custom = HashSet::new();
    loop {
        let mut changed = false;
        for (name, body) in &definitions {
            if !custom.contains(name)
                && body
                    .iter()
                    .any(|line| line_invokes_paragraph_request(line, &custom))
            {
                custom.insert(name.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (custom, definition_lines)
}

fn is_custom_paragraph_macro(line: &str, custom: &HashSet<String>) -> bool {
    let trimmed = line.trim_start();
    let Some(name) = macro_request_at(trimmed) else {
        return false;
    };
    custom.contains(&format!(".{}", name))
}

pub fn insert_no_adjust(roff: &str) -> String {
    let source_lines = split_roff_lines(roff);
    let lines: Vec<&str> = source_lines.iter().map(|(text, _)| *text).collect();
    let eols: Vec<&'static str> = source_lines.iter().map(|(_, eol)| *eol).collect();
    let protected = protected_lines(&lines);
    let (custom_macros, definition_lines) = custom_paragraph_macros(&lines, &protected);
    let default_eol = eols
        .iter()
        .copied()
        .find(|eol| !eol.is_empty())
        .unwrap_or("\n");
    let mut result: Vec<(&str, &'static str)> = Vec::with_capacity(lines.len() + 16);
    let mut th_seen = false;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if protected[i] || definition_lines[i] {
            result.push((line, eols[i]));
            i += 1;
            continue;
        }

        if !th_seen && is_th_line(line) {
            th_seen = true;
            result.push((line, eols[i]));
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                append_na(&mut result, default_eol);
            }
            i += 1;
            continue;
        }

        if is_paragraph_macro(line) || is_custom_paragraph_macro(line, &custom_macros) {
            if is_tag_next_line_macro(line) {
                // The tag comes from the next input line. Directives before the
                // tag have no effect because the tag trap restores adjustment.
                let mut j = i + 1;
                while j < lines.len() && is_na_line(lines[j]) {
                    j += 1;
                }
                if j < lines.len() && !protected[j] {
                    result.push((line, eols[i]));
                    result.push((lines[j], eols[j]));
                    if j + 1 >= lines.len() || !is_na_line(lines[j + 1]) {
                        append_na(&mut result, default_eol);
                    }
                    i = j + 1;
                    continue;
                }
            }

            result.push((line, eols[i]));
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                append_na(&mut result, default_eol);
            }
            i += 1;
            continue;
        }

        result.push((line, eols[i]));
        i += 1;
    }

    let mut output = String::with_capacity(roff.len() + 256);
    for (line, eol) in result {
        output.push_str(line);
        output.push_str(eol);
    }
    output
}
