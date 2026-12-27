use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, tr_args};
use crate::translation::formatting::{
    self, is_control_line, is_macro_with_boundary, protected_lines, split_roff_lines,
    trim_end_roff_whitespace,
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
    #[serde(default)]
    text: Option<String>,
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
            Self::String(id) => id.parse().map_err(|_| {
                tr_args(
                    "invalid translation segment id: {}",
                    std::slice::from_ref(id),
                )
            }),
        }
    }
}

enum Part {
    Raw(String),
    Segment(usize),
}

struct PreparedSegment {
    id: usize,
    original: String,
    prefix: String,
    suffix: String,
    eol: &'static str,
    model_text: String,
    placeholders: Vec<String>,
    is_heading: bool,
    is_protected: bool,
}

pub struct PreparedDocument {
    parts: Vec<Part>,
    segments: Vec<PreparedSegment>,
}

impl PreparedDocument {
    pub fn prepare(roff: &str) -> Result<Self, String> {
        let source_lines = split_roff_lines(roff);
        let original_lines: Vec<&str> = source_lines.iter().map(|(text, _)| *text).collect();
        let eols: Vec<&'static str> = source_lines.iter().map(|(_, eol)| *eol).collect();
        let protected = protected_lines(&original_lines);
        let working_lines: Vec<String> = original_lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                if protected[index] {
                    (*line).to_string()
                } else {
                    convert_font_macro_line(line).unwrap_or_else(|| (*line).to_string())
                }
            })
            .collect();
        let lines: Vec<&str> = working_lines.iter().map(String::as_str).collect();

        let mut document = Self {
            parts: Vec::new(),
            segments: Vec::new(),
        };
        let mut index = 0;
        let mut next_line_is_tag = false;

        while index < lines.len() {
            let line = lines[index];
            let original_line = original_lines[index];
            let eol = eols[index];

            if next_line_is_tag {
                next_line_is_tag = false;
                if !line.trim().is_empty()
                    && !is_control_line(line)
                    && !protected[index]
                    && let Some(segment) =
                        parse_single_line(line, original_line, eol, document.segments.len(), false)
                {
                    document.push_segment(segment);
                } else {
                    document.push_raw(original_line, eol);
                }
                index += 1;
                continue;
            }

            if line.trim().is_empty() {
                document.push_raw(original_line, eol);
                index += 1;
                continue;
            }

            if protected[index] {
                if is_control_line(line) {
                    document.push_raw(original_line, eol);
                } else if let Some(segment) =
                    parse_single_line(line, original_line, eol, document.segments.len(), true)
                {
                    document.push_segment(segment);
                } else {
                    document.push_raw(original_line, eol);
                }
                index += 1;
                continue;
            }

            if is_control_line(line) {
                if is_next_line_tag_macro(line) {
                    next_line_is_tag = true;
                }
                if let Some(segment) =
                    parse_heading(line, original_line, eol, document.segments.len())
                {
                    document.push_segment(segment);
                } else {
                    document.push_raw(original_line, eol);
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

            if let Some(segment) = parse_paragraph(
                &lines[start..index],
                &original_lines[start..index],
                &eols[start..index],
                document.segments.len(),
            ) {
                document.push_segment(segment);
            } else {
                for line_index in start..index {
                    document.push_raw(original_lines[line_index], eols[line_index]);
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
        serde_json::to_string(&request).map_err(|error| {
            tr_args(
                "Failed to serialize translation request: {}",
                &[error.to_string()],
            )
        })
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

        Err(tr_args(
            "Failed to parse translation JSON response: {}",
            &[last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| tr("empty response"))],
        ))
    }

    fn apply_translations(&self, translations: Vec<ResponseSegment>) -> Result<String, String> {
        let mut by_id = HashMap::with_capacity(translations.len());
        for segment in translations {
            let id = segment.id.as_usize()?;
            if id >= self.segments.len() {
                return Err(tr_args(
                    "unexpected translation segment id: {}",
                    &[id.to_string()],
                ));
            }
            if by_id.insert(id, segment.text).is_some() {
                return Err(tr_args(
                    "duplicate translation segment id: {}",
                    &[id.to_string()],
                ));
            }
        }

        let mut output = String::new();
        for part in &self.parts {
            match part {
                Part::Raw(raw) => output.push_str(raw),
                Part::Segment(id) => {
                    let segment = &self.segments[*id];
                    let Some(Some(translated)) = by_id.remove(&segment.id) else {
                        output.push_str(&segment.original);
                        continue;
                    };
                    if translated.contains('\\') {
                        return Err(tr_args(
                            "translation segment {} contains an unexpected roff escape",
                            &[segment.id.to_string()],
                        ));
                    }
                    let translated = translated.replace(['\r', '\n'], " ");
                    let restored =
                        restore_placeholders(&translated, &segment.placeholders, segment.id)?;
                    let mut line = String::new();
                    line.push_str(&segment.prefix);
                    if !segment.is_heading && restored.trim_start().starts_with(['.', '\'']) {
                        line.push_str("\\&");
                    }
                    line.push_str(&restored);
                    line.push_str(&segment.suffix);
                    if segment.is_protected {
                        output.push_str(&line);
                        output.push_str(segment.eol);
                    } else {
                        line.push('\n');
                        let normalized = formatting::normalize_text_spaces(&line);
                        let wrapped = formatting::break_long_cjk_lines(&normalized);
                        let body = wrapped.strip_suffix('\n').unwrap_or(&wrapped);
                        let separator = if segment.eol.is_empty() {
                            "\n"
                        } else {
                            segment.eol
                        };
                        let mut first = true;
                        for part in body.split('\n') {
                            if !first {
                                output.push_str(separator);
                            }
                            output.push_str(part);
                            first = false;
                        }
                        output.push_str(segment.eol);
                    }
                }
            }
        }
        Ok(output)
    }

    fn push_raw(&mut self, line: &str, eol: &str) {
        if let Some(Part::Raw(raw)) = self.parts.last_mut() {
            raw.push_str(line);
            raw.push_str(eol);
        } else {
            self.parts.push(Part::Raw(format!("{}{}", line, eol)));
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
    is_macro_with_boundary(trimmed, ".TP") || is_macro_with_boundary(trimmed, ".TQ")
}

fn convert_font_macro_line(line: &str) -> Option<String> {
    let trailing_backslashes = line.chars().rev().take_while(|&ch| ch == '\\').count();
    if trailing_backslashes % 2 == 1 {
        return None;
    }
    let leading_len = line.len() - line.trim_start().len();
    let leading = &line[..leading_len];
    let rest = &line[leading_len..];
    let after_dot = rest.strip_prefix('.')?;
    let name_end = after_dot.find([' ', '\t']).unwrap_or(after_dot.len());
    let name = &after_dot[..name_end];
    let after_name = &after_dot[name_end..];
    if !after_name.starts_with([' ', '\t']) {
        return None;
    }
    let args_raw = after_name.trim_start_matches([' ', '\t']);
    if args_raw.trim().is_empty() {
        return None;
    }
    let args = parse_macro_args(args_raw)?;
    if args.is_empty() {
        return None;
    }

    let (converted, continues) = match name {
        "B" | "I" | "SM" | "SB" => {
            let content = args.join(" ");
            let (content, continues) = split_trailing_continuation(&content);
            let converted = match name {
                "B" => format!("\\fB{}\\fP", content),
                "I" => format!("\\fI{}\\fP", content),
                "SM" => format!("\\s-1{}\\s+1", content),
                "SB" => format!("\\s-1\\fB{}\\fP\\s+1", content),
                _ => unreachable!(),
            };
            (converted, continues)
        }
        "BR" => render_alternating_fonts(&args, "BR"),
        "BI" => render_alternating_fonts(&args, "BI"),
        "IB" => render_alternating_fonts(&args, "IB"),
        "IR" => render_alternating_fonts(&args, "IR"),
        "RB" => render_alternating_fonts(&args, "RB"),
        "RI" => render_alternating_fonts(&args, "RI"),
        _ => return None,
    };

    let mut output = format!("{}{}", leading, converted);
    if continues {
        output.push_str("\\c");
    }
    Some(output)
}

fn render_alternating_fonts(args: &[String], fonts: &str) -> (String, bool) {
    let fonts: Vec<char> = fonts.chars().collect();
    let last_index = args.len() - 1;
    let (last_content, continues) = split_trailing_continuation(&args[last_index]);
    let mut output = String::new();
    for (index, arg) in args.iter().enumerate() {
        let arg = if index == last_index {
            last_content
        } else {
            arg.as_str()
        };
        output.push_str("\\f");
        output.push(fonts[index % fonts.len()]);
        output.push_str(arg);
    }
    output.push_str("\\fP");
    (output, continues)
}

fn split_trailing_continuation(text: &str) -> (&str, bool) {
    match strip_trailing_line_continuation(text) {
        Some(stripped) => (stripped, true),
        None => (text, false),
    }
}

fn strip_roff_comment(input: &str) -> &str {
    let mut index = 0;
    while index < input.len() {
        let rest = &input[index..];
        let ch = rest.chars().next().unwrap();
        if ch == '\\' {
            let after = &rest[1..];
            if let Some(next) = after.chars().next() {
                if next == '"' {
                    return &input[..index];
                }
                index += 1 + next.len_utf8();
                continue;
            }
            break;
        }
        index += ch.len_utf8();
    }
    input
}

fn parse_macro_args(input: &str) -> Option<Vec<String>> {
    let input = strip_roff_comment(input);
    let mut args = Vec::new();
    let mut index = 0;

    while index < input.len() {
        let rest = &input[index..];
        let ch = rest.chars().next()?;
        if ch == ' ' || ch == '\t' {
            index += 1;
            continue;
        }

        let mut arg = String::new();
        if ch == '"' {
            index += 1;
            let mut closed = false;
            while index < input.len() {
                let rest = &input[index..];
                let ch = rest.chars().next()?;
                if ch == '"' {
                    index += 1;
                    closed = true;
                    break;
                }
                if ch == '\\' {
                    arg.push(ch);
                    index += 1;
                    if index < input.len() {
                        let next = input[index..].chars().next()?;
                        arg.push(next);
                        index += next.len_utf8();
                    }
                } else {
                    arg.push(ch);
                    index += ch.len_utf8();
                }
            }
            if !closed {
                return None;
            }
            if index < input.len() {
                let next = input[index..].chars().next()?;
                if next != ' ' && next != '\t' {
                    return None;
                }
            }
        } else {
            while index < input.len() {
                let rest = &input[index..];
                let ch = rest.chars().next()?;
                if ch == ' ' || ch == '\t' {
                    break;
                }
                if ch == '\\' {
                    arg.push(ch);
                    index += 1;
                    if index < input.len() {
                        let next = input[index..].chars().next()?;
                        arg.push(next);
                        index += next.len_utf8();
                    }
                } else {
                    arg.push(ch);
                    index += ch.len_utf8();
                }
            }
        }
        args.push(arg);
    }

    Some(args)
}

fn parse_heading(
    line: &str,
    original_line: &str,
    eol: &'static str,
    id: usize,
) -> Option<PreparedSegment> {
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
    let argument = trim_end_roff_whitespace(argument);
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
    let text = protect_escapes(inner, &mut placeholders);
    if text.trim().is_empty() {
        return None;
    }

    Some(PreparedSegment {
        id,
        original: format!("{}{}", original_line, eol),
        prefix: format!("{}{}{}{}", leading, macro_name, whitespace, open_quote),
        suffix: close_quote.to_string(),
        eol,
        model_text: text,
        placeholders,
        is_heading: true,
        is_protected: false,
    })
}

fn parse_single_line(
    line: &str,
    original_line: &str,
    eol: &'static str,
    id: usize,
    is_protected: bool,
) -> Option<PreparedSegment> {
    if line.trim().is_empty() {
        return None;
    }
    let leading_len = line.len() - line.trim_start().len();
    let leading = &line[..leading_len];
    let without_trailing = trim_end_roff_whitespace(line);
    let body = &line[leading_len..without_trailing.len()];
    let trailing = &line[without_trailing.len()..];

    let mut placeholders = Vec::new();
    let text = protect_escapes(body, &mut placeholders);
    if text.trim().is_empty() {
        return None;
    }

    Some(PreparedSegment {
        id,
        original: format!("{}{}", original_line, eol),
        prefix: leading.to_string(),
        suffix: trailing.to_string(),
        eol,
        model_text: text,
        placeholders,
        is_heading: false,
        is_protected,
    })
}

fn strip_trailing_line_continuation(text: &str) -> Option<&str> {
    let before_c = text.strip_suffix('c')?;
    let slash_count = before_c.chars().rev().take_while(|&ch| ch == '\\').count();
    if slash_count % 2 == 1 {
        Some(&before_c[..before_c.len() - 1])
    } else {
        None
    }
}

fn parse_paragraph(
    lines: &[&str],
    original_lines: &[&str],
    original_eols: &[&'static str],
    id: usize,
) -> Option<PreparedSegment> {
    let first = *lines.first()?;
    let leading_len = first.len() - first.trim_start().len();
    let prefix = &first[..leading_len];

    let mut placeholders = Vec::new();
    let mut model_text = String::new();
    let mut join_without_space = false;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = trim_end_roff_whitespace(line.trim_start());
        if trimmed.is_empty() {
            return None;
        }
        let (content, continues) = if index + 1 < lines.len() {
            match strip_trailing_line_continuation(trimmed) {
                Some(content) => (content, true),
                None => (trimmed, false),
            }
        } else {
            (trimmed, false)
        };
        let part = protect_escapes(content, &mut placeholders);
        if !model_text.is_empty() && !join_without_space {
            model_text.push(' ');
        }
        model_text.push_str(&part);
        join_without_space = continues;
    }
    if model_text.trim().is_empty() {
        return None;
    }

    let mut original = String::new();
    for (line, eol) in original_lines.iter().zip(original_eols) {
        original.push_str(line);
        original.push_str(eol);
    }
    let eol = original_eols.last().copied().unwrap_or("");
    Some(PreparedSegment {
        id,
        original,
        prefix: prefix.to_string(),
        suffix: String::new(),
        eol,
        model_text,
        placeholders,
        is_heading: false,
        is_protected: false,
    })
}

fn protect_escapes(text: &str, placeholders: &mut Vec<String>) -> String {
    let mut output = String::with_capacity(text.len());
    let mut index = 0;

    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("[[") {
            let placeholder_id = placeholders.len();
            placeholders.push("[".to_string());
            output.push_str(&format!("[[{}]]", placeholder_id));
            index += 1;
            continue;
        }
        if rest.starts_with("]]") {
            let placeholder_id = placeholders.len();
            placeholders.push("]".to_string());
            output.push_str(&format!("[[{}]]", placeholder_id));
            index += 1;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        if ch == '\\' {
            let length = escape_length(rest);
            let placeholder_id = placeholders.len();
            placeholders.push(rest[..length].to_string());
            output.push_str(&format!("[[{}]]", placeholder_id));
            index += length;
            continue;
        }

        output.push(ch);
        index += ch.len_utf8();
    }

    output
}

fn escape_length(input: &str) -> usize {
    let mut chars = input.char_indices();
    let (_, slash) = chars.next().expect("escape starts with a character");
    if slash != '\\' {
        return 0;
    }
    let Some((code_index, code)) = chars.next() else {
        return input.len();
    };
    let after = &input[code_index + code.len_utf8()..];

    let consumed_after = match code {
        'f' | '*' | 'm' | 'M' | 'F' | 'Y' | 'g' | 'k' => {
            consume_escape_argument(after, false).unwrap_or(after.len())
        }
        's' | 'n' => consume_escape_argument(after, true).unwrap_or(after.len()),
        'A' | 'b' | 'B' | 'C' | 'D' | 'h' | 'H' | 'l' | 'L' | 'N' | 'o' | 'R' | 'V' | 'v' | 'w'
        | 'X' | 'Z' => consume_delimited_escape(after),
        '(' => consume_n_chars(after, 2).unwrap_or(after.len()),
        '[' => after
            .find(']')
            .map(|position| position + 1)
            .unwrap_or(after.len()),
        _ => 0,
    };

    code_index + code.len_utf8() + consumed_after
}

fn consume_delimited_escape(after: &str) -> usize {
    let Some(delimiter) = after.chars().next() else {
        return 0;
    };
    let delimiter_len = delimiter.len_utf8();
    let rest = &after[delimiter_len..];
    rest.find(delimiter)
        .map(|position| delimiter_len + position + delimiter_len)
        .unwrap_or(after.len())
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

fn parse_placeholder(rest: &str) -> Option<(usize, usize)> {
    let after_open = rest.strip_prefix("[[")?;
    let relative_end = after_open.find("]]")?;
    let token = &after_open[..relative_end];
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let placeholder = token.parse::<usize>().ok()?;
    Some((placeholder, 2 + relative_end + 2))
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
        if rest.starts_with("[[") {
            if let Some((placeholder, consumed)) = parse_placeholder(rest) {
                if placeholder >= placeholders.len() || used[placeholder] {
                    return Err(tr_args(
                        "unexpected placeholder [[{}]] in translation segment {}",
                        &[placeholder.to_string(), segment_id.to_string()],
                    ));
                }
                used[placeholder] = true;
                output.push_str(&placeholders[placeholder]);
                index += consumed;
                continue;
            }
            if rest[1..].starts_with("[[")
                && let Some((placeholder, _)) = parse_placeholder(&rest[1..])
            {
                if placeholder >= placeholders.len() || used[placeholder] {
                    return Err(tr_args(
                        "unexpected placeholder [[{}]] in translation segment {}",
                        &[placeholder.to_string(), segment_id.to_string()],
                    ));
                }
                output.push('[');
                index += 1;
                continue;
            }
            return Err(tr_args(
                "malformed placeholder in translation segment {}",
                &[segment_id.to_string()],
            ));
        }

        let ch = rest.chars().next().unwrap();
        output.push(ch);
        index += ch.len_utf8();
    }

    if used.iter().any(|used| !*used) {
        return Err(tr_args(
            "missing placeholder in translation segment {}",
            &[segment_id.to_string()],
        ));
    }

    Ok(output)
}
