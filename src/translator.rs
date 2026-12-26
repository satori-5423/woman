use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::config::Config;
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
    /// DeepSeek V4 thinking toggle: `{"thinking":{"type":"enabled|disabled"}}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<Thinking>,
    /// Used only when thinking is enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
}

#[derive(Serialize)]
struct Thinking {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

/// Read a cached translation, apply the current roff normalization, and write
/// it back if the content changed.
pub fn refresh_cached_translation(path: &std::path::Path) -> Result<(), String> {
    let content = crate::gzip::read_gzip_file(path)?;
    let fixed = crate::formatting::finalize_roff(&content);
    if fixed != content {
        crate::gzip::write_gzip_file(path, &fixed)?;
    }
    Ok(())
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

/// Read the body incrementally and stop at the terminal SSE event instead of
/// waiting for the server to close the connection. The size cap limits runaway
/// model output relative to the source page.
fn read_sse_body(
    mut response: reqwest::blocking::Response,
    source_len: usize,
    debug: bool,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let max_bytes = std::cmp::max(source_len * 50, 1_000_000);

    let mut body = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = response
            .read(&mut buf)
            .map_err(|e| format!("Failed to read response body: {}", e))?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
        if sse_done_received(&body) {
            break;
        }
        if body.len() > max_bytes {
            if debug {
                dump_response_body(&body, "last_response_overrun.txt");
            }
            return Err(format!(
                "API response exceeded the {} byte safety cap (source was {} bytes); \
                 the model appears to be generating an abnormally large amount of output. \
                 Try a different model (e.g. `woman model set-model deepseek-chat`), or inspect \
                 the raw response with WOMAN_DEBUG=1.",
                max_bytes, source_len
            ));
        }
    }
    Ok(body)
}

/// Check for the terminal `data: [DONE]` event at a line boundary, allowing
/// trailing whitespace-only content on that line.
fn sse_done_received(body: &[u8]) -> bool {
    const DONE: &[u8] = b"data: [DONE]";
    body.windows(DONE.len())
        .position(|w| w == DONE)
        .map(|pos| {
            if pos != 0 && body[pos - 1] != b'\n' {
                return false;
            }
            let after = &body[pos + DONE.len()..];
            let end = after
                .iter()
                .position(|&b| b == b'\n')
                .unwrap_or(after.len());
            after[..end]
                .iter()
                .all(|&b| b == b' ' || b == b'\t' || b == b'\r')
        })
        .unwrap_or(false)
}

/// Translate roff content into `locale` using the configured chat endpoint.
pub fn translate_man_page(
    content: &str,
    locale: &str,
    config: &Config,
    api_url: &str,
) -> Result<String, String> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let system_prompt = prompts::build_system_prompt(locale);

    let thinking_enabled = config.thinking.eq_ignore_ascii_case("enabled");
    let request_body = ChatRequest {
        model: config.active_model.clone(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: system_prompt,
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
        thinking: Some(Thinking {
            kind: if thinking_enabled {
                "enabled".to_string()
            } else {
                "disabled".to_string()
            },
        }),
        reasoning_effort: thinking_enabled.then(|| config.reasoning_effort.clone()),
    };

    let url = format!("{}/chat/completions", api_url.trim_end_matches('/'));

    let debug = debug_enabled();
    let t0 = std::time::Instant::now();

    let response = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", config.api_key))
        .json(&request_body)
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

    let body_bytes = read_sse_body(response, content.len(), debug)?;
    if debug {
        dump_response_body(&body_bytes, "last_response.txt");
        eprintln!(
            "[woman][timing] response body received: {:.1}s ({} bytes)",
            t0.elapsed().as_secs_f64(),
            body_bytes.len()
        );
    }

    let body_text = String::from_utf8_lossy(&body_bytes);

    if let Ok(parsed) = serde_json::from_str::<ChatResponse>(&body_text) {
        if parsed.choices.is_empty() {
            return Err("API response contained no choices".to_string());
        }
        let translated_content = &parsed.choices[0].message.content;
        let fixed = crate::formatting::finalize_roff(translated_content);
        if debug {
            eprintln!(
                "[woman][timing] translation total: {:.1}s\n",
                t0.elapsed().as_secs_f64()
            );
        }
        return Ok(fixed);
    }

    let translated = parse_sse_stream(&body_text)?;
    if debug {
        eprintln!(
            "[woman][timing] SSE parsed: {:.1}s",
            t0.elapsed().as_secs_f64()
        );
    }
    if translated.is_empty() {
        return Err("API streaming response contained no content".to_string());
    }

    let fixed = crate::formatting::finalize_roff(&translated);
    if debug {
        eprintln!(
            "[woman][timing] translation total: {:.1}s\n",
            t0.elapsed().as_secs_f64()
        );
    }
    Ok(fixed)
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
        content: String,
    }

    #[derive(Deserialize)]
    struct StreamChunk {
        choices: Vec<StreamChoice>,
    }

    let mut full_content = String::new();

    for event in body.split("\n\n") {
        let event = event.trim();
        if event.is_empty() {
            continue;
        }

        for line in event.lines() {
            let line = line.trim();
            if line == "data: [DONE]" {
                continue;
            }
            let Some(data) = line
                .strip_prefix("data: ")
                .or_else(|| line.strip_prefix("data:"))
                .map(str::trim)
            else {
                continue;
            };
            if data.is_empty() {
                continue;
            }

            if let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) {
                if let Some(choice) = chunk.choices.first() {
                    full_content.push_str(&choice.delta.content);
                }
            } else if let Ok(value) = serde_json::from_str::<serde_json::Value>(data)
                && let Some(err) = value.get("error")
            {
                return Err(format!("API streaming error: {}", err));
            }
        }
    }

    Ok(full_content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sse_done_detection() {
        assert!(sse_done_received(b"data: [DONE]\n\n"));
        assert!(sse_done_received(b"data: hello\n\ndata: [DONE]\n\n"));
        assert!(sse_done_received(b"\n\ndata: [DONE]"));
        assert!(!sse_done_received(b"data: [DONE"));
        assert!(!sse_done_received(b"xdata: [DONE]\n"));
        assert!(!sse_done_received(b""));
        assert!(!sse_done_received(b"data: [DONE]foo"));
    }

    #[test]
    fn test_chat_request_thinking_disabled_serialization() {
        let req = ChatRequest {
            model: "deepseek-v4-flash".to_string(),
            messages: vec![],
            temperature: 0.0,
            stream: true,
            thinking: Some(Thinking {
                kind: "disabled".to_string(),
            }),
            reasoning_effort: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(
            json.contains("\"thinking\":{\"type\":\"disabled\"}"),
            "{}",
            json
        );
        assert!(!json.contains("reasoning_effort"), "{}", json);
    }

    #[test]
    fn test_chat_request_thinking_enabled_serialization() {
        let req = ChatRequest {
            model: "deepseek-v4-flash".to_string(),
            messages: vec![],
            temperature: 0.0,
            stream: true,
            thinking: Some(Thinking {
                kind: "enabled".to_string(),
            }),
            reasoning_effort: Some("low".to_string()),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(
            json.contains("\"thinking\":{\"type\":\"enabled\"}"),
            "{}",
            json
        );
        assert!(json.contains("\"reasoning_effort\":\"low\""), "{}", json);
    }

    #[test]
    fn test_parse_sse_stream_compact_data_prefix() {
        let body = "data:{\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n\
                    data:{\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n\n\
                    data: [DONE]\n\n";
        assert_eq!(parse_sse_stream(body).unwrap(), "你好世界");
    }
}
