use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::translation::formatting::{
    self, is_control_line, is_macro_with_boundary, protected_lines,
};

#[derive(Serialize)]
struct TranslationRequest<'a> {
    locale: &'a str,
    segments: Vec<RequestSegment<'a>>,
}

#[derive(Serialize)]
struct RequestSegment<'a> {
    id: usize,
    text: &'a str,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TranslationResponse {
    Wrapped { translations: Vec<ResponseSegment> },
    Bare(Vec<ResponseSegment>),
}

#[derive(Deserialize)]
struct ResponseSegment {
    id: SegmentId,
    text: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SegmentId {
    Number(usize),
    String(String),
}

impl SegmentId {
    fn as_usize(&self) -> Result<usize, String> {
        match self {
            Self::Number(id) => Ok(*id),
            Self::String(id) => id
                .parse()
                .map_err(|_| format!("invalid translation segment id: {}", id)),
        }
    }
}

enum Part {
    Raw(String),
    Segment(usize),
}

struct PreparedSegment {
    id: usize,
    prefix: String,
    suffix: String,
    model_text: String,
    placeholders: Vec<String>,
    is_heading: bool,
}

pub struct PreparedDocument {
    parts: Vec<Part>,
    segments: Vec<PreparedSegment>,
}

impl PreparedDocument {
    pub fn prepare(roff: &str) -> Result<Self, String> {
        let lines: Vec<&str> = roff.lines().collect();
        let protected = protected_lines(&lines);
        let mut document = Self {
            parts: Vec::new(),
            segments: Vec::new(),
        };
        let mut index = 0;
        let mut next_line_is_tag = false;

        while index < lines.len() {
            let line = lines[index];

            if next_line_is_tag {
                document.push_raw(line);
                next_line_is_tag = false;
                index += 1;
                continue;
            }

            if protected[index] {
                document.push_raw(line);
                index += 1;
                continue;
            }

            if line.trim().is_empty() {
                document.push_raw(line);
                index += 1;
                continue;
            }

            if is_control_line(line) {
                if is_next_line_tag_macro(line) {
                    next_line_is_tag = true;
                }
                if let Some(segment) = parse_heading(line, document.segments.len()) {
                    document.push_segment(segment);
                } else {
                    document.push_raw(line);
                }
                index += 1;
                continue;
            }

            let start = index;
            while index < lines.len()
                && !protected[index]
                && !lines[index].trim().is_empty()
                && !is_control_line(lines[index])
            {
                index += 1;
            }

            if let Some(segment) = parse_paragraph(&lines[start..index], document.segments.len()) {
                document.push_segment(segment);
            } else {
                for line in &lines[start..index] {
                    document.push_raw(line);
                }
            }
        }

        Ok(document)
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    pub fn request_json(&self, locale: &str) -> Result<String, String> {
        let request = TranslationRequest {
            locale,
            segments: self
                .segments
                .iter()
                .map(|segment| RequestSegment {
                    id: segment.id,
                    text: &segment.model_text,
                })
                .collect(),
        };
        serde_json::to_string(&request)
            .map_err(|error| format!("Failed to serialize translation request: {}", error))
    }

    pub fn apply_response(&self, response: &str) -> Result<String, String> {
        let trimmed = response.trim();
        let mut candidates = vec![trimmed.to_string()];

        let stripped = formatting::strip_markdown_code_blocks(trimmed);
        if stripped != trimmed {
            candidates.push(stripped);
        }

        if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}'))
            && start < end
        {
            candidates.push(trimmed[start..=end].to_string());
        }

        let mut last_error = None;
        for candidate in candidates {
            match serde_json::from_str::<TranslationResponse>(&candidate) {
                Ok(response) => {
                    let translations = match response {
                        TranslationResponse::Wrapped { translations } => translations,
                        TranslationResponse::Bare(translations) => translations,
                    };
                    return self.apply_translations(translations);
                }
                Err(error) => last_error = Some(error),
            }
        }

        Err(format!(
            "Failed to parse translation JSON response: {}",
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "empty response".to_string())
        ))
    }

    fn apply_translations(&self, translations: Vec<ResponseSegment>) -> Result<String, String> {
        if translations.len() != self.segments.len() {
            return Err(format!(
                "Translation response returned {} segments, expected {}",
                translations.len(),
                self.segments.len()
            ));
        }

        let mut by_id = HashMap::with_capacity(translations.len());
        for segment in translations {
            let id = segment.id.as_usize()?;
            if id >= self.segments.len() {
                return Err(format!("unexpected translation segment id: {}", id));
            }
            if by_id.insert(id, segment.text).is_some() {
                return Err(format!("duplicate translation segment id: {}", id));
            }
        }

        let mut output = String::new();
        for part in &self.parts {
            match part {
                Part::Raw(raw) => output.push_str(raw),
                Part::Segment(id) => {
                    let segment = &self.segments[*id];
                    let translated = by_id
                        .remove(&segment.id)
                        .ok_or_else(|| format!("missing translation segment id: {}", segment.id))?;
                    if translated.contains('\\') {
                        return Err(format!(
                            "translation segment {} contains an unexpected roff escape",
                            segment.id
                        ));
                    }
                    let translated = translated.replace(['\r', '\n'], " ");
                    let restored =
                        restore_placeholders(&translated, &segment.placeholders, segment.id)?;
                    output.push_str(&segment.prefix);
                    if !segment.is_heading && restored.trim_start().starts_with(['.', '\'']) {
                        output.push_str("\\&");
                    }
                    output.push_str(&restored);
                    output.push_str(&segment.suffix);
                }
            }
        }
        Ok(output)
    }

    fn push_raw(&mut self, line: &str) {
        if let Some(Part::Raw(raw)) = self.parts.last_mut() {
            raw.push_str(line);
            raw.push('\n');
        } else {
            self.parts.push(Part::Raw(format!("{}\n", line)));
        }
    }

    fn push_segment(&mut self, segment: PreparedSegment) {
        let id = segment.id;
        self.segments.push(segment);
        self.parts.push(Part::Segment(id));
    }
}

fn is_next_line_tag_macro(line: &str) -> bool {
    let trimmed = line.trim();
    is_macro_with_boundary(trimmed, ".TP")
        || is_macro_with_boundary(trimmed, ".HP")
        || trimmed == ".IP"
}

fn parse_heading(line: &str, id: usize) -> Option<PreparedSegment> {
    let leading_len = line.len() - line.trim_start().len();
    let leading = &line[..leading_len];
    let rest = &line[leading_len..];

    let macro_name = if is_macro_with_boundary(rest, ".SH") {
        ".SH"
    } else if is_macro_with_boundary(rest, ".SS") {
        ".SS"
    } else {
        return None;
    };

    let after = &rest[macro_name.len()..];
    let whitespace_len = after.len() - after.trim_start_matches([' ', '\t']).len();
    let whitespace = &after[..whitespace_len];
    let argument = &after[whitespace_len..];
    let argument = argument.trim_end();
    if argument.is_empty() {
        return None;
    }

    let (open_quote, close_quote, inner) = if argument.len() >= 2
        && ((argument.starts_with('"') && argument.ends_with('"'))
            || (argument.starts_with('\'') && argument.ends_with('\'')))
    {
        (
            &argument[..1],
            &argument[argument.len() - 1..],
            &argument[1..argument.len() - 1],
        )
    } else {
        ("", "", argument)
    };

    let mut placeholders = Vec::new();
    let text = protect_escapes(inner, &mut placeholders)?;
    if text.trim().is_empty() {
        return None;
    }

    Some(PreparedSegment {
        id,
        prefix: format!("{}{}{}{}", leading, macro_name, whitespace, open_quote),
        suffix: format!("{}\n", close_quote),
        model_text: text,
        placeholders,
        is_heading: true,
    })
}

fn parse_paragraph(lines: &[&str], id: usize) -> Option<PreparedSegment> {
    let first = *lines.first()?;
    let leading_len = first.len() - first.trim_start().len();
    let prefix = &first[..leading_len];

    let mut placeholders = Vec::new();
    let mut text_parts = Vec::with_capacity(lines.len());
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        text_parts.push(protect_escapes(trimmed, &mut placeholders)?);
    }

    let model_text = text_parts.join(" ");
    if model_text.trim().is_empty() {
        return None;
    }

    Some(PreparedSegment {
        id,
        prefix: prefix.to_string(),
        suffix: "\n".to_string(),
        model_text,
        placeholders,
        is_heading: false,
    })
}

fn protect_escapes(text: &str, placeholders: &mut Vec<String>) -> Option<String> {
    if text.contains("[[") || text.contains("]]") {
        return None;
    }

    let mut output = String::with_capacity(text.len());
    let mut index = 0;

    while index < text.len() {
        let rest = &text[index..];
        let ch = rest.chars().next()?;
        if ch != '\\' {
            output.push(ch);
            index += ch.len_utf8();
            continue;
        }

        let length = escape_length(rest)?;
        let placeholder_id = placeholders.len();
        placeholders.push(rest[..length].to_string());
        output.push_str(&format!("[[{}]]", placeholder_id));
        index += length;
    }

    Some(output)
}

fn escape_length(input: &str) -> Option<usize> {
    let mut chars = input.char_indices();
    let (_, slash) = chars.next()?;
    if slash != '\\' {
        return None;
    }
    let (code_index, code) = chars.next()?;
    if code_index != 1 {
        return None;
    }
    let after = &input[code_index + code.len_utf8()..];

    let consumed_after = match code {
        'f' => consume_escape_argument(after, false)?,
        's' => consume_escape_argument(after, true)?,
        '(' => consume_n_chars(after, 2)?,
        '[' => after.find(']')? + 1,
        '-' | 'e' | '&' | ' ' | '~' | '|' | '^' | '%' | ':' | '0' | 't' | 'a' | 'd' | 'u' | 'r'
        | '.' | ',' | '/' | '\\' | '\'' | '`' => 0,
        _ => return None,
    };

    Some(code_index + code.len_utf8() + consumed_after)
}

fn consume_escape_argument(after: &str, allow_sign: bool) -> Option<usize> {
    let mut rest = after;
    let mut consumed = 0;

    if allow_sign && (rest.starts_with('+') || rest.starts_with('-')) {
        consumed += 1;
        rest = &rest[1..];
    }

    let first = rest.chars().next()?;
    match first {
        '[' => Some(consumed + rest.find(']')? + 1),
        '(' => Some(consumed + 1 + consume_n_chars(&rest[1..], 2)?),
        _ => Some(consumed + first.len_utf8()),
    }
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

fn restore_placeholders(
    text: &str,
    placeholders: &[String],
    segment_id: usize,
) -> Result<String, String> {
    let mut output = String::with_capacity(text.len());
    let mut used = vec![false; placeholders.len()];
    let mut index = 0;

    while index < text.len() {
        let rest = &text[index..];
        if let Some(after_open) = rest.strip_prefix("[[")
            && let Some(relative_end) = after_open.find("]]")
            && let Ok(placeholder) = after_open[..relative_end].parse::<usize>()
        {
            if placeholder >= placeholders.len() || used[placeholder] {
                return Err(format!(
                    "unexpected placeholder [[{}]] in translation segment {}",
                    placeholder, segment_id
                ));
            }
            used[placeholder] = true;
            output.push_str(&placeholders[placeholder]);
            index += 2 + relative_end + 2;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        output.push(ch);
        index += ch.len_utf8();
    }

    if used.iter().any(|used| !*used) {
        return Err(format!(
            "missing placeholder in translation segment {}",
            segment_id
        ));
    }

    Ok(output)
}
