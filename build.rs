use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
enum Field {
    Id,
    Str,
}

fn parse_quoted(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.len() < 2 || !input.starts_with('"') || !input.ends_with('"') {
        return Err(format!("invalid PO string literal: {}", input));
    }
    let mut output = String::new();
    let mut chars = input[1..input.len() - 1].chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        let escaped = chars
            .next()
            .ok_or_else(|| "unterminated escape in PO string".to_string())?;
        match escaped {
            'n' => output.push('\n'),
            'r' => output.push('\r'),
            't' => output.push('\t'),
            'a' => output.push('\x07'),
            'b' => output.push('\x08'),
            'f' => output.push('\x0c'),
            'v' => output.push('\x0b'),
            '"' => output.push('"'),
            '\\' => output.push('\\'),
            'x' => {
                let mut hex = String::new();
                for _ in 0..2 {
                    hex.push(
                        chars
                            .next()
                            .ok_or_else(|| "short hex escape in PO string".to_string())?,
                    );
                }
                let value = u8::from_str_radix(&hex, 16)
                    .map_err(|_| format!("invalid hex escape in PO string: \\x{}", hex))?;
                output.push(value as char);
            }
            '0'..='7' => {
                let mut octal = String::new();
                octal.push(escaped);
                for _ in 0..2 {
                    match chars.peek().copied() {
                        Some(next @ '0'..='7') => {
                            octal.push(next);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                let value = u8::from_str_radix(&octal, 8)
                    .map_err(|_| format!("invalid octal escape in PO string: \\{}", octal))?;
                output.push(value as char);
            }
            other => output.push(other),
        }
    }
    Ok(output)
}

fn finish_entry(
    entries: &mut Vec<(String, String)>,
    seen_id: &mut bool,
    seen_str: &mut bool,
    fuzzy: &mut bool,
    id: &mut String,
    translated: &mut String,
) -> Result<(), String> {
    if !*seen_id {
        return Ok(());
    }
    if !*seen_str {
        return Err("PO entry has msgid without msgstr".to_string());
    }
    if !*fuzzy && !id.is_empty() && !translated.is_empty() {
        if entries.iter().any(|(existing, _)| existing == id) {
            return Err(format!("duplicate PO msgid: {}", id));
        }
        entries.push((id.clone(), translated.clone()));
    }
    *seen_id = false;
    *seen_str = false;
    *fuzzy = false;
    id.clear();
    translated.clear();
    Ok(())
}

fn parse_po(path: &Path) -> Result<Vec<(String, String)>, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {}", path.display(), error))?;
    let mut entries = Vec::new();
    let mut id = String::new();
    let mut translated = String::new();
    let mut field = None;
    let mut seen_id = false;
    let mut seen_str = false;
    let mut fuzzy = false;

    for (line_number, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            finish_entry(
                &mut entries,
                &mut seen_id,
                &mut seen_str,
                &mut fuzzy,
                &mut id,
                &mut translated,
            )
            .map_err(|error| format!("{}:{}: {}", path.display(), line_number + 1, error))?;
            continue;
        }
        if trimmed.starts_with('#') {
            if trimmed.starts_with("#,")
                && trimmed[2..].split(',').any(|flag| flag.trim() == "fuzzy")
            {
                fuzzy = true;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("msgid ") {
            finish_entry(
                &mut entries,
                &mut seen_id,
                &mut seen_str,
                &mut fuzzy,
                &mut id,
                &mut translated,
            )
            .map_err(|error| format!("{}:{}: {}", path.display(), line_number + 1, error))?;
            id = parse_quoted(rest)
                .map_err(|error| format!("{}:{}: {}", path.display(), line_number + 1, error))?;
            field = Some(Field::Id);
            seen_id = true;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("msgstr ") {
            translated = parse_quoted(rest)
                .map_err(|error| format!("{}:{}: {}", path.display(), line_number + 1, error))?;
            field = Some(Field::Str);
            seen_str = true;
            continue;
        }
        if trimmed.starts_with('"') {
            let value = parse_quoted(trimmed)
                .map_err(|error| format!("{}:{}: {}", path.display(), line_number + 1, error))?;
            match field {
                Some(Field::Id) => id.push_str(&value),
                Some(Field::Str) => translated.push_str(&value),
                None => {
                    return Err(format!(
                        "{}:{}: string continuation without msgid or msgstr",
                        path.display(),
                        line_number + 1
                    ));
                }
            }
            continue;
        }
        if trimmed.starts_with("msgctxt ") {
            return Err(format!(
                "{}:{}: msgctxt is not supported",
                path.display(),
                line_number + 1
            ));
        }
    }

    finish_entry(
        &mut entries,
        &mut seen_id,
        &mut seen_str,
        &mut fuzzy,
        &mut id,
        &mut translated,
    )
    .map_err(|error| format!("{}: {}", path.display(), error))?;
    Ok(entries)
}

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"));
    let po_dir = manifest_dir.join("po");
    println!("cargo:rerun-if-changed={}", po_dir.display());
    println!("cargo:rerun-if-changed=build.rs");

    let mut catalogs: Vec<(String, Vec<(String, String)>)> = Vec::new();
    if let Ok(read_dir) = fs::read_dir(&po_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("po") {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            let locale = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("PO file name is not valid UTF-8")
                .to_string();
            let catalog = parse_po(&path).unwrap_or_else(|error| panic!("{}", error));
            catalogs.push((locale, catalog));
        }
    }
    catalogs.sort_by(|left, right| left.0.cmp(&right.0));

    let mut generated = String::new();
    generated.push_str("pub(crate) const AVAILABLE_LOCALES: &[&str] = &[\n");
    for (locale, _) in &catalogs {
        generated.push_str(&format!("    {:?},\n", locale));
    }
    generated.push_str("];\n\n");
    generated
        .push_str("pub(crate) fn lookup(locale: &str, msgid: &str) -> Option<&'static str> {\n");
    generated.push_str("    let _ = msgid;\n");
    generated.push_str("    match locale {\n");
    for (locale, entries) in &catalogs {
        generated.push_str(&format!("        {:?} => match msgid {{\n", locale));
        for (msgid, msgstr) in entries {
            generated.push_str(&format!("            {:?} => Some({:?}),\n", msgid, msgstr));
        }
        generated.push_str("            _ => None,\n        },\n");
    }
    generated.push_str("        _ => None,\n    }\n}\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is not set"));
    let output_path = out_dir.join("translations.rs");
    fs::write(&output_path, generated)
        .unwrap_or_else(|error| panic!("failed to write {}: {}", output_path.display(), error));
}
