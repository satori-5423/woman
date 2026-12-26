use serde::Deserialize;

use super::debug::dump_response_body;
use super::request::ChatResponse;

/// Read the body incrementally and stop after the terminal SSE line instead of
/// waiting for the server to close the connection. The size cap limits runaway
/// model output relative to the source page.
pub(super) fn read_response_body(
    mut response: reqwest::blocking::Response,
    source_len: usize,
    debug: bool,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let max_bytes = std::cmp::max(source_len * 50, 1_000_000);
    let mut body = Vec::new();
    let mut buf = [0u8; 8192];
    let mut line_start = 0;

    loop {
        let count = response
            .read(&mut buf)
            .map_err(|e| format!("Failed to read response body: {}", e))?;
        if count == 0 {
            break;
        }

        let old_len = body.len();
        body.extend_from_slice(&buf[..count]);

        if body.len() > max_bytes {
            if debug {
                dump_response_body(&body, "last_response_overrun.txt");
            }
            return Err(format!(
                "API response exceeded the {} byte safety cap (source was {} bytes); \
                 the model appears to be generating an abnormally large amount of output. \
                 Try a different model with `woman model set-model <name>`, or inspect \
                 the raw response with WOMAN_DEBUG=1.",
                max_bytes, source_len
            ));
        }

        let mut cursor = old_len;
        while let Some(offset) = body[cursor..].iter().position(|&byte| byte == b'\n') {
            let line_end = cursor + offset + 1;
            if is_sse_done_line(&body[line_start..line_end]) {
                return Ok(body);
            }
            line_start = line_end;
            cursor = line_end;
        }
    }

    Ok(body)
}

/// Match an SSE data line whose payload is exactly `[DONE]`.
fn is_sse_done_line(line: &[u8]) -> bool {
    let line = line.trim_ascii();
    let Some(data) = line.strip_prefix(b"data:") else {
        return false;
    };
    data.trim_ascii() == b"[DONE]"
}

pub(super) fn extract_translation(body: &[u8]) -> Result<String, String> {
    let body_text = String::from_utf8_lossy(body);

    if let Ok(parsed) = serde_json::from_str::<ChatResponse>(&body_text) {
        let choice = parsed
            .choices
            .first()
            .ok_or_else(|| "API response contained no choices".to_string())?;
        return Ok(choice.message.content.clone());
    }

    let content = parse_sse_stream(&body_text)?;
    if content.is_empty() {
        return Err("API streaming response contained no content".to_string());
    }
    Ok(content)
}

/// Concatenate the content deltas from an SSE chat completion stream.
fn parse_sse_stream(body: &str) -> Result<String, String> {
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
                    return Err(format!("API streaming error: {}", error));
                }
                return Err(format!(
                    "Failed to parse streaming response: {}",
                    chunk_error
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sse_done_line_detection() {
        assert!(is_sse_done_line(b"data: [DONE]\n"));
        assert!(is_sse_done_line(b"data:[DONE]\r\n"));
        assert!(is_sse_done_line(b"  data: [DONE]  "));
        assert!(!is_sse_done_line(b"data: [DONE"));
        assert!(!is_sse_done_line(b"xdata: [DONE]\n"));
        assert!(!is_sse_done_line(b""));
        assert!(!is_sse_done_line(b"data: [DONE]foo\n"));
    }

    #[test]
    fn test_parse_sse_stream_compact_data_prefix() {
        let body = "data:{\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n\
                    data:{\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n\n\
                    data: [DONE]\n\n";
        assert_eq!(parse_sse_stream(body).unwrap(), "你好世界");
    }

    #[test]
    fn test_parse_sse_stream_crlf_and_multiline_data() {
        let body = "data: {\"choices\":[{\"delta\":\r\n\
                    data: {\"content\":\"你好\"}}]}\r\n\r\n\
                    data: {\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\r\n\r\n\
                    data: [DONE]\r\n\r\n";
        assert_eq!(parse_sse_stream(body).unwrap(), "你好世界");
    }

    #[test]
    fn test_parse_sse_stream_reports_api_error() {
        let body = "data: {\"error\":{\"message\":\"bad request\"}}\n\n";
        let error = parse_sse_stream(body).unwrap_err();
        assert!(error.contains("bad request"));
    }

    #[test]
    fn test_parse_sse_stream_rejects_invalid_json() {
        let body = "data: not-json\n\n";
        let error = parse_sse_stream(body).unwrap_err();
        assert!(error.contains("Failed to parse streaming response"));
    }

    #[test]
    fn test_extract_translation_from_json_response() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"译文"}}]}"#;
        assert_eq!(extract_translation(body.as_bytes()).unwrap(), "译文");
    }
}
