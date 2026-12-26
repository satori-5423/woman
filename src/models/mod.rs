use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Provider;

pub const USER_AGENT: &str = concat!("woman/", env!("CARGO_PKG_VERSION"));

pub fn default_api_url(provider: Provider) -> &'static str {
    match provider {
        Provider::OpenAi => "https://api.openai.com/v1",
        Provider::DeepSeek => "https://api.deepseek.com/v1",
        Provider::Ollama => "http://127.0.0.1:11434/v1",
        Provider::OpenCodeGo => "https://opencode.ai/inference/go/openai/v1",
    }
}

pub fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::OpenAi => "OpenAI-compatible",
        Provider::DeepSeek => "DeepSeek",
        Provider::Ollama => "Ollama",
        Provider::OpenCodeGo => "OpenCode Go",
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub owned_by: String,
}

/// Use the configured URL when present, otherwise the provider default.
pub fn resolve_api_url(provider: Provider, configured_url: &str) -> String {
    let configured = configured_url.trim().trim_end_matches('/');
    if configured.is_empty() {
        default_api_url(provider).to_string()
    } else {
        configured.to_string()
    }
}

/// Resolve the API key, falling back to the OpenCode CLI for OpenCode Go.
pub fn resolve_api_key(provider: Provider, configured_key: &str) -> Result<String, String> {
    let configured = configured_key.trim();
    if !configured.is_empty() {
        return Ok(configured.to_string());
    }

    match provider {
        Provider::Ollama => Ok(String::new()),
        Provider::OpenCodeGo => opencode_cli_access_token().ok_or_else(|| {
            "Error: API key is not configured for OpenCode Go, and no active OpenCode CLI credential was found.\nSign in with OpenCode or set a key with: woman model set-key <api_key>"
                .to_string()
        }),
        Provider::OpenAi | Provider::DeepSeek => Err(
            "Error: API key is not configured.\nPlease set one with: woman model set-key <api_key>"
                .to_string(),
        ),
    }
}

pub fn chat_completions_url(api_url: &str) -> String {
    format!("{}/chat/completions", api_url.trim_end_matches('/'))
}

pub fn models_url(api_url: &str) -> String {
    format!("{}/models", api_url.trim_end_matches('/'))
}

pub fn opencode_session_id() -> &'static str {
    static SESSION: OnceLock<String> = OnceLock::new();
    SESSION.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        format!("woman-{}-{}", std::process::id(), nanos)
    })
}

fn opencode_cli_access_token() -> Option<String> {
    let output = std::process::Command::new("opencode")
        .args(["auth", "export"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_opencode_export(&output.stdout, unix_time_millis())
}

fn parse_opencode_export(bytes: &[u8], now_millis: u64) -> Option<String> {
    let credentials: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let entry = credentials.as_array()?.iter().find(|entry| {
        entry.get("integrationID").and_then(|value| value.as_str()) == Some("opencode")
            && entry.get("active").and_then(|value| value.as_bool()) == Some(true)
    })?;
    let value = entry.get("value")?;
    if value
        .get("expires")
        .and_then(|expires| expires.as_u64())
        .is_some_and(|expires| expires <= now_millis)
    {
        return None;
    }
    value
        .get("access")
        .and_then(|access| access.as_str())
        .filter(|access| !access.is_empty())
        .map(str::to_string)
}

fn unix_time_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

pub fn fetch_models(api_key: &str, api_url: &str) -> Result<Vec<ModelInfo>, String> {
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let url = models_url(api_url);
    let mut request = client.get(&url).header("Accept", "application/json");
    if !api_key.is_empty() {
        request = request.header("Authorization", format!("Bearer {}", api_key));
    }

    let response = request
        .send()
        .map_err(|e| format!("HTTP request to {} failed: {}", url, e))?;

    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().unwrap_or_default();
        return Err(format!(
            "API returned error status ({}): {}",
            status, error_text
        ));
    }

    let body_text = response
        .text()
        .map_err(|e| format!("Failed to read response text: {}", e))?;

    #[derive(Deserialize)]
    struct ModelsResponse {
        data: Vec<ModelInfo>,
    }

    let parsed: ModelsResponse = serde_json::from_str(&body_text).map_err(|e| {
        format!(
            "Failed to parse models JSON response: {}. Response was: {}",
            e, body_text
        )
    })?;

    Ok(parsed.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_provider_default_and_custom_api_urls() {
        assert_eq!(
            resolve_api_url(Provider::OpenAi, ""),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            resolve_api_url(Provider::DeepSeek, ""),
            "https://api.deepseek.com/v1"
        );
        assert_eq!(
            resolve_api_url(Provider::Ollama, ""),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            resolve_api_url(Provider::OpenCodeGo, ""),
            "https://opencode.ai/inference/go/openai/v1"
        );
        assert_eq!(
            resolve_api_url(Provider::Ollama, " http://gpu:11434/v1/ "),
            "http://gpu:11434/v1"
        );
    }

    #[test]
    fn builds_endpoint_urls() {
        assert_eq!(
            chat_completions_url("https://example.invalid/v1/"),
            "https://example.invalid/v1/chat/completions"
        );
        assert_eq!(
            models_url("https://example.invalid/v1/"),
            "https://example.invalid/v1/models"
        );
    }

    #[test]
    fn resolves_provider_api_keys() {
        assert_eq!(
            resolve_api_key(Provider::DeepSeek, "configured").unwrap(),
            "configured"
        );
        assert_eq!(resolve_api_key(Provider::Ollama, "").unwrap(), "");
        assert!(resolve_api_key(Provider::OpenAi, "").is_err());
        assert!(resolve_api_key(Provider::DeepSeek, "").is_err());
    }

    #[test]
    fn parses_active_opencode_cli_credentials() {
        let credentials = br#"[
            {"integrationID":"opencode","active":false,"value":{"access":"old","expires":9999999999999}},
            {"integrationID":"opencode","active":true,"value":{"access":"token","expires":9999999999999}}
        ]"#;
        assert_eq!(
            parse_opencode_export(credentials, 1).as_deref(),
            Some("token")
        );

        let expired = br#"[{"integrationID":"opencode","active":true,"value":{"access":"token","expires":1}}]"#;
        assert_eq!(parse_opencode_export(expired, 2), None);
    }
}
