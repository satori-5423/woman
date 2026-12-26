use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::config::{Config, Provider, ReasoningEffort, ThinkingMode};
use crate::models;
use crate::prompts;

#[derive(Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f64,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<Thinking>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<ReasoningEffort>,
}

#[derive(Serialize)]
struct Thinking {
    #[serde(rename = "type")]
    kind: ThinkingMode,
}

fn build_chat_request(config: &Config, locale: &str, content: &str) -> ChatRequest {
    let deepseek = config.provider == Provider::DeepSeek;
    let thinking_enabled = deepseek && config.thinking == ThinkingMode::Enabled;

    ChatRequest {
        model: config.active_model.clone(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: prompts::build_system_prompt(locale),
            },
            ChatMessage {
                role: "user".to_string(),
                content: format!(
                    "Here is the original English man page content:\n\n{}",
                    content
                ),
            },
        ],
        temperature: 0.0,
        stream: true,
        thinking: deepseek.then_some(Thinking {
            kind: config.thinking,
        }),
        reasoning_effort: thinking_enabled.then_some(config.reasoning_effort),
    }
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

/// Returns true when `WOMAN_DEBUG=1` is set, enabling timing diagnostics on stderr.
fn debug_enabled() -> bool {
    std::env::var("WOMAN_DEBUG")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Save the raw API response body under the woman debug directory (best effort).
fn dump_response_body(body: &[u8], filename: &str) {
    if let Ok(dir) = crate::config::get_woman_dir().map(|d| d.join("debug"))
        && std::fs::create_dir_all(&dir).is_ok()
    {
        let path = dir.join(filename);
        match std::fs::write(&path, body) {
            Ok(()) => eprintln!("[woman] raw response saved to {}", path.display()),
            Err(e) => eprintln!("[woman] warning: could not save debug response: {}", e),
        }
    }
}

/// Read the body incrementally and stop after the terminal SSE line instead of
/// waiting for the server to close the connection. The size cap limits runaway
/// model output relative to the source page.
fn read_response_body(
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

/// Translate roff content into `locale` using the configured chat endpoint.
pub fn translate_man_page(
    content: &str,
    locale: &str,
    config: &Config,
    api_url: &str,
    api_key: &str,
) -> Result<String, String> {
    let client = Client::builder()
        .user_agent(models::USER_AGENT)
        .timeout(std::time::Duration::from_secs(300))
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let request_body = build_chat_request(config, locale, content);
    let url = models::chat_completions_url(api_url);

    let debug = debug_enabled();
    let t0 = std::time::Instant::now();

    let mut request = client.post(&url).json(&request_body);
    if !api_key.is_empty() {
        request = request.header("Authorization", format!("Bearer {}", api_key));
    }
    if config.provider == Provider::OpenCodeGo {
        request = request.header("x-opencode-session", models::opencode_session_id());
    }
    let response = request
        .send()
        .map_err(|e| format!("HTTP request failed: {}", e))?;
    if debug {
        eprintln!(
            "[woman][timing] request sent: {:.1}s",
            t0.elapsed().as_secs_f64()
        );
    }

    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().unwrap_or_default();
        return Err(format!(
            "API returned error status ({}): {}",
            status, error_text
        ));
    }

    let body_bytes = read_response_body(response, content.len(), debug)?;
    if debug {
        dump_response_body(&body_bytes, "last_response.txt");
        eprintln!(
            "[woman][timing] response body received: {:.1}s ({} bytes)",
            t0.elapsed().as_secs_f64(),
            body_bytes.len()
        );
    }

    let translated = extract_translation(&body_bytes)?;
    let fixed = crate::formatting::finalize_roff(&translated);
    if debug {
        eprintln!(
            "[woman][timing] translation total: {:.1}s\n",
            t0.elapsed().as_secs_f64()
        );
    }
    Ok(fixed)
}

fn extract_translation(body: &[u8]) -> Result<String, String> {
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
    fn test_openai_compatible_request_omits_provider_fields() {
        let config = Config {
            provider: Provider::OpenAi,
            active_model: "test-model".to_string(),
            ..Config::default()
        };
        let req = build_chat_request(&config, "zh_CN.UTF-8", ".TH TEST 1\n");
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"model\":\"test-model\""), "{}", json);
        assert!(json.contains("\"stream\":true"), "{}", json);
        assert!(!json.contains("thinking"), "{}", json);
        assert!(!json.contains("reasoning_effort"), "{}", json);
    }

    #[test]
    fn test_deepseek_request_includes_thinking_fields() {
        let config = Config {
            provider: Provider::DeepSeek,
            active_model: "deepseek-test".to_string(),
            thinking: ThinkingMode::Enabled,
            reasoning_effort: ReasoningEffort::High,
            ..Config::default()
        };
        let req = build_chat_request(&config, "zh_CN.UTF-8", ".TH TEST 1\n");
        let json = serde_json::to_string(&req).unwrap();
        assert!(
            json.contains("\"thinking\":{\"type\":\"enabled\"}"),
            "{}",
            json
        );
        assert!(json.contains("\"reasoning_effort\":\"high\""), "{}", json);

        let config = Config {
            thinking: ThinkingMode::Disabled,
            ..config
        };
        let json =
            serde_json::to_string(&build_chat_request(&config, "zh_CN.UTF-8", ".TH TEST 1\n"))
                .unwrap();
        assert!(
            json.contains("\"thinking\":{\"type\":\"disabled\"}"),
            "{}",
            json
        );
        assert!(!json.contains("reasoning_effort"), "{}", json);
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
