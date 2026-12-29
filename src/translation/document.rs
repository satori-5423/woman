use std::collections::{BTreeMap, HashMap};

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
    Wrapped {
        translations: Vec<ResponseSegment>,
        #[serde(default)]
        glossary: Option<serde_json::Value>,
    },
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
    source_start: usize,
    source_end: usize,
    is_heading: bool,
    is_protected: bool,
}

#[derive(Debug, Clone)]
pub struct DocumentChunk {
    pub start: usize,
    pub end: usize,
    pub source: String,
}

pub struct PreparedDocument {
    source: String,
    parts: Vec<Part>,
    segments: Vec<PreparedSegment>,
}

pub(crate) struct ChunkTranslations {
    pub translations: HashMap<usize, Option<String>>,
    pub errors: Vec<ChunkSegmentError>,
    pub glossary: BTreeMap<String, String>,
}

pub(crate) struct ChunkSegmentError {
    pub id: usize,
    pub message: String,
    pub feedback: String,
}

impl PreparedDocument {
    pub fn prepare(roff: &str) -> Result<Self, String> {
        let source_lines = split_roff_lines(roff);
        let original_lines: Vec<&str> = source_lines.iter().map(|(text, _)| *text).collect();
        let eols: Vec<&'static str> = source_lines.iter().map(|(_, eol)| *eol).collect();
        let mut line_offsets = Vec::with_capacity(source_lines.len() + 1);
        let mut offset = 0;
        for (line, eol) in &source_lines {
            line_offsets.push(offset);
            offset += line.len() + eol.len();
        }
        line_offsets.push(offset);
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
            source: roff.to_string(),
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
                    && let Some(segment) = parse_single_line(
                        line,
                        original_line,
                        eol,
                        document.segments.len(),
                        line_offsets[index],
                        line_offsets[index + 1],
                        false,
                    )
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
                } else if let Some(segment) = parse_single_line(
                    line,
                    original_line,
                    eol,
                    document.segments.len(),
                    line_offsets[index],
                    line_offsets[index + 1],
                    true,
                ) {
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
                if let Some(segment) = parse_heading(
                    line,
                    original_line,
                    eol,
                    document.segments.len(),
                    line_offsets[index],
                    line_offsets[index + 1],
                ) {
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
                line_offsets[start],
                line_offsets[index],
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
        self.request_json_range(locale, 0, self.segments.len())
    }

    pub fn request_json_range(
        &self,
        locale: &str,
        start: usize,
        end: usize,
    ) -> Result<String, String> {
        debug_assert!(start <= end && end <= self.segments.len());
        let request = TranslationRequest {
            locale,
            segments: self.segments[start..end]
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

    pub fn request_json_ids(&self, locale: &str, ids: &[usize]) -> Result<String, String> {
        debug_assert!(ids.iter().all(|id| *id < self.segments.len()));
        let request = TranslationRequest {
            locale,
            segments: ids
                .iter()
                .map(|id| {
                    let segment = &self.segments[*id];
                    RequestSegment {
                        id: segment.id,
                        text: &segment.model_text,
                    }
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

    pub fn source_for_ids(&self, ids: &[usize], max_bytes: usize) -> String {
        debug_assert!(!ids.is_empty() && ids.iter().all(|id| *id < self.segments.len()));
        let segments_len: usize = ids.iter().map(|id| self.segment_json_len(*id)).sum();
        let source_start = self.segments[ids[0]].source_start;
        let source_end = self.segments[*ids.last().unwrap()].source_end;
        if self.source.len() + segments_len + 256 <= max_bytes {
            self.source.clone()
        } else {
            self.source[source_start..source_end].to_string()
        }
    }

    pub fn chunks(&self, max_bytes: usize) -> Vec<DocumentChunk> {
        if self.segments.is_empty() {
            return Vec::new();
        }

        let mut chunks = Vec::new();
        let mut start = 0;
        while start < self.segments.len() {
            let mut end = start;
            let mut segments_len = 0usize;
            let first_source_start = self.segments[start].source_start;

            while end < self.segments.len() {
                let segment = &self.segments[end];
                let segment_len = self.segment_json_len(end);
                let next_segments_len = segments_len + segment_len;
                let source_len = segment.source_end.saturating_sub(first_source_start);
                let total_len = next_segments_len + source_len + 256;
                if end > start && total_len > max_bytes {
                    break;
                }
                segments_len = next_segments_len;
                end += 1;
                if total_len > max_bytes {
                    break;
                }
            }

            chunks.push(self.chunk_for(start, end, max_bytes));
            start = end;
        }
        chunks
    }

    pub fn chunk_for(&self, start: usize, end: usize, max_bytes: usize) -> DocumentChunk {
        debug_assert!(start < end && end <= self.segments.len());
        let segments_len: usize = (start..end).map(|index| self.segment_json_len(index)).sum();
        let source_start = self.segments[start].source_start;
        let source_end = self.segments[end - 1].source_end;
        let excerpt = &self.source[source_start..source_end];
        let source = if self.source.len() + segments_len + 256 <= max_bytes {
            self.source.clone()
        } else {
            excerpt.to_string()
        };
        DocumentChunk { start, end, source }
    }

    fn segment_json_len(&self, index: usize) -> usize {
        let segment = &self.segments[index];
        let text_len = serde_json::to_string(&segment.model_text)
            .map(|text| text.len())
            .unwrap_or(segment.model_text.len());
        // `{"id":<digits>,"text":<text>},`
        16 + segment.id.to_string().len() + text_len
    }

    pub fn apply_response(&self, response: &str) -> Result<String, String> {
        let parsed = self.parse_response_chunk(response, 0, self.segments.len())?;
        if let Some(error) = parsed.errors.into_iter().next() {
            return Err(error.message);
        }
        Ok(self.render(parsed.translations))
    }

    pub(crate) fn parse_response_chunk(
        &self,
        response: &str,
        start: usize,
        end: usize,
    ) -> Result<ChunkTranslations, String> {
        let allowed = |id: usize| id >= start && id < end;
        self.parse_response_with(response, &allowed)
    }

    pub(crate) fn parse_response_ids(
        &self,
        response: &str,
        ids: &[usize],
    ) -> Result<ChunkTranslations, String> {
        let allowed = |id: usize| ids.binary_search(&id).is_ok();
        self.parse_response_with(response, &allowed)
    }

    fn parse_response_with(
        &self,
        response: &str,
        allowed: &dyn Fn(usize) -> bool,
    ) -> Result<ChunkTranslations, String> {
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
                    let (translations, glossary) = match response {
                        TranslationResponse::Wrapped {
                            translations,
                            glossary,
                        } => (translations, parse_glossary(glossary)),
                        TranslationResponse::Bare(translations) => (translations, BTreeMap::new()),
                    };
                    return self.validate_translations(translations, allowed, glossary);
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

    fn validate_translations(
        &self,
        translations: Vec<ResponseSegment>,
        allowed: &dyn Fn(usize) -> bool,
        glossary: BTreeMap<String, String>,
    ) -> Result<ChunkTranslations, String> {
        let mut by_id = HashMap::with_capacity(translations.len());
        for segment in translations {
            let id = segment.id.as_usize()?;
            if !allowed(id) {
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

        let mut ids: Vec<usize> = by_id.keys().copied().collect();
        ids.sort_unstable();
        let mut restored = HashMap::with_capacity(by_id.len());
        let mut errors = Vec::new();
        for id in ids {
            let raw = by_id.remove(&id).unwrap();
            let text = match raw {
                Some(translated) => {
                    let segment = &self.segments[id];
                    if translated.contains('\\') {
                        errors.push(ChunkSegmentError {
                            id,
                            message: tr_args(
                                "translation segment {} contains an unexpected roff escape",
                                &[segment.id.to_string()],
                            ),
                            feedback: "the translation contained an unexpected roff escape; do not add roff markup".to_string(),
                        });
                        continue;
                    }
                    let normalized = translated.replace(['\r', '\n'], " ");
                    match restore_placeholders(&normalized, &segment.placeholders, segment.id) {
                        Ok(text) => Some(text),
                        Err(error) => {
                            let missing =
                                missing_placeholder_ids(&normalized, segment.placeholders.len());
                            let feedback = if missing.is_empty() {
                                "placeholders were used incorrectly; preserve every original placeholder exactly once without adding or changing placeholders".to_string()
                            } else {
                                format!(
                                    "missing placeholders {}",
                                    missing
                                        .iter()
                                        .map(|id| format!("[[{}]]", id))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            };
                            errors.push(ChunkSegmentError {
                                id,
                                message: error,
                                feedback,
                            });
                            continue;
                        }
                    }
                }
                None => None,
            };
            restored.insert(id, text);
        }
        Ok(ChunkTranslations {
            translations: restored,
            errors,
            glossary,
        })
    }

    pub(crate) fn render(&self, mut translations: HashMap<usize, Option<String>>) -> String {
        let mut output = String::new();
        for part in &self.parts {
            match part {
                Part::Raw(raw) => output.push_str(raw),
                Part::Segment(id) => {
                    let segment = &self.segments[*id];
                    let Some(Some(restored)) = translations.remove(&segment.id) else {
                        output.push_str(&segment.original);
                        continue;
                    };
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
        output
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
    source_start: usize,
    source_end: usize,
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
        source_start,
        source_end,
        is_heading: true,
        is_protected: false,
    })
}

fn parse_single_line(
    line: &str,
    original_line: &str,
    eol: &'static str,
    id: usize,
    source_start: usize,
    source_end: usize,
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
        source_start,
        source_end,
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
    source_start: usize,
    source_end: usize,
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
        source_start,
        source_end,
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

fn parse_glossary(value: Option<serde_json::Value>) -> BTreeMap<String, String> {
    let Some(serde_json::Value::Object(entries)) = value else {
        return BTreeMap::new();
    };
    entries
        .into_iter()
        .filter_map(|(source, target)| {
            let target = target.as_str()?;
            if source.trim().is_empty() || target.trim().is_empty() {
                None
            } else {
                Some((source.trim().to_string(), target.trim().to_string()))
            }
        })
        .collect()
}

fn missing_placeholder_ids(text: &str, count: usize) -> Vec<usize> {
    let mut used = vec![false; count];
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("[[") {
            if let Some((placeholder, consumed)) = parse_placeholder(rest) {
                if placeholder < count {
                    used[placeholder] = true;
                }
                index += consumed;
                continue;
            }
            if rest[1..].starts_with("[[") {
                index += 1;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap();
        index += ch.len_utf8();
    }
    used.iter()
        .enumerate()
        .filter_map(|(id, used)| (!*used).then_some(id))
        .collect()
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
