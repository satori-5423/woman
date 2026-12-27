use serde::Deserialize;

use crate::i18n::{tr, tr_args};

use super::request::ChatResponse;

// Match an SSE data line whose payload is exactly `[DONE]`.
pub fn is_sse_done_line(line: &[u8]) -> bool {
    let line = line.trim_ascii();
    let Some(data) = line.strip_prefix(b"data:") else {
        return false;
    };
    data.trim_ascii() == b"[DONE]"
}

pub fn extract_translation(body: &[u8]) -> Result<String, String> {
    let body_text = String::from_utf8_lossy(body);

    if let Ok(parsed) = serde_json::from_str::<ChatResponse>(&body_text) {
        let choice = parsed
            .choices
            .first()
            .ok_or_else(|| tr("API response contained no choices"))?;
        return Ok(choice.message.content.clone());
    }

    if !body_text.lines().any(|line| line.starts_with("data:")) {
        return Err(tr(
            "Failed to parse API response: expected a JSON chat completion or SSE stream",
        ));
    }

    let content = parse_sse_stream(&body_text)?;
    if content.is_empty() {
        return Err(tr("API streaming response contained no content"));
    }
    Ok(content)
}

// Concatenate the content deltas from an SSE chat completion stream.
pub fn parse_sse_stream(body: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct StreamChoice {
        delta: StreamDelta,
    }

    #[derive(Deserialize)]
    struct StreamDelta {
        #[serde(default)]
        content: Option<String>,
    }

    #[derive(Deserialize)]
    struct StreamChunk {
        choices: Vec<StreamChoice>,
    }

    fn append_event(data_lines: &[&str], content: &mut String) -> Result<(), String> {
        if data_lines.is_empty() {
            return Ok(());
        }

        let data = data_lines.join("\n");
        let data = data.trim();
        if data.is_empty() {
            return Ok(());
        }

        match serde_json::from_str::<StreamChunk>(data) {
            Ok(chunk) => {
                if let Some(choice) = chunk.choices.first()
                    && let Some(text) = &choice.delta.content
                {
                    content.push_str(text);
                }
            }
            Err(chunk_error) => {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(data)
                    && let Some(error) = value.get("error")
                {
                    return Err(tr_args("API streaming error: {}", &[error.to_string()]));
                }
                return Err(tr_args(
                    "Failed to parse streaming response: {}",
                    &[chunk_error.to_string()],
                ));
            }
        }

        Ok(())
    }

    let mut content = String::new();
    let mut data_lines = Vec::new();

    for line in body.lines() {
        if line.is_empty() {
            append_event(&data_lines, &mut content)?;
            data_lines.clear();
            continue;
        }

        if line.starts_with(':') {
            continue;
        }

        let Some(value) = line.strip_prefix("data:") else {
            continue;
        };
        let value = value.strip_prefix(' ').unwrap_or(value);

        if value.trim() == "[DONE]" {
            append_event(&data_lines, &mut content)?;
            return Ok(content);
        }

        data_lines.push(value);
    }

    append_event(&data_lines, &mut content)?;
    Ok(content)
}
