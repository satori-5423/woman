use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use super::{ModelProvider, Transport, USER_AGENT, optional_api_key};
use crate::config::Config;

use crate::i18n::{tr, tr_args};
pub struct Ollama;

pub static PROVIDER: Ollama = Ollama;

impl ModelProvider for Ollama {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn name(&self) -> &'static str {
        "Ollama"
    }

    fn default_api_url(&self) -> &'static str {
        "http://127.0.0.1:11434/v1"
    }

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String> {
        Ok(optional_api_key(configured_key))
    }

    fn transport(&self) -> Transport {
        Transport::Ollama
    }
}

#[derive(Serialize)]
struct OllamaMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct OllamaResponseMessage {
    content: String,
}

#[derive(Deserialize)]
struct OllamaChatResponse {
    message: OllamaResponseMessage,
}

#[derive(Serialize)]
struct OllamaOptions {
    num_ctx: u32,
    temperature: f64,
}

#[derive(Serialize)]
struct OllamaChatRequest {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
    think: bool,
    options: OllamaOptions,
}

pub fn chat(
    config: &Config,
    system_prompt: &str,
    user_content: &str,
    api_url: &str,
    api_key: &str,
) -> Result<String, String> {
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| tr_args("Failed to create HTTP client: {}", &[e.to_string()]))?;

    let request_body = OllamaChatRequest {
        model: config.active_model.clone(),
        messages: vec![
            OllamaMessage {
                role: "system".to_string(),
                content: system_prompt.to_string(),
            },
            OllamaMessage {
                role: "user".to_string(),
                content: user_content.to_string(),
            },
        ],
        stream: false,
        think: false,
        options: OllamaOptions {
            num_ctx: config.ollama_context,
            temperature: 0.0,
        },
    };

    let url = native_chat_url(api_url);
    let mut request = client.post(&url).json(&request_body);
    if !api_key.is_empty() {
        request = request.header("Authorization", format!("Bearer {}", api_key));
    }

    let response = request
        .send()
        .map_err(|e| tr_args("HTTP request failed: {}", &[e.to_string()]))?;
    let status = response.status();
    let body = response
        .text()
        .map_err(|e| tr_args("Failed to read response body: {}", &[e.to_string()]))?;

    if !status.is_success() {
        return Err(tr_args(
            "API returned error status ({}): {}",
            &[status.to_string(), body],
        ));
    }

    let parsed: OllamaChatResponse = serde_json::from_str(&body).map_err(|e| {
        tr_args(
            "Failed to parse Ollama response: {}. Response was: {}",
            &[e.to_string(), body.clone()],
        )
    })?;
    if parsed.message.content.is_empty() {
        return Err(tr("Ollama returned no content"));
    }
    Ok(parsed.message.content)
}

pub fn native_chat_url(api_url: &str) -> String {
    let base = api_url.trim().trim_end_matches('/');
    let base = base.strip_suffix("/v1").unwrap_or(base);
    format!("{}/api/chat", base.trim_end_matches('/'))
}
