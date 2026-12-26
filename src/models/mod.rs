use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::Config;
use crate::system::secrets;

pub mod deepseek;
pub mod ollama;
pub mod openai;
pub mod opencode;
pub mod opencode_go;

pub const USER_AGENT: &str = concat!("woman/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Http,
    Ollama,
    OpenCodeCli,
}

pub trait ModelProvider: Sync {
    fn id(&self) -> &'static str;

    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    fn name(&self) -> &'static str;

    fn default_api_url(&self) -> &'static str;

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String>;

    fn transport(&self) -> Transport {
        Transport::Http
    }

    fn fetch_models(&self, api_key: &str, api_url: &str) -> Result<Vec<ModelInfo>, String> {
        fetch_http_models(api_key, api_url)
    }

    fn supports_thinking(&self) -> bool {
        false
    }

    fn credential_hint(&self, _configured_key: &str) -> Option<&'static str> {
        None
    }

    fn extra_body(&self, _config: &Config) -> Map<String, Value> {
        Map::new()
    }

    fn extra_headers(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }
}

pub static PROVIDERS: &[&'static dyn ModelProvider] = &[
    &openai::PROVIDER,
    &deepseek::PROVIDER,
    &ollama::PROVIDER,
    &opencode_go::PROVIDER,
    &opencode::PROVIDER,
];

pub fn resolve_provider(id: &str) -> Result<&'static dyn ModelProvider, String> {
    let id = id.trim();
    PROVIDERS
        .iter()
        .copied()
        .find(|provider| {
            provider.id().eq_ignore_ascii_case(id)
                || provider
                    .aliases()
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(id))
        })
        .ok_or_else(|| {
            format!(
                "Error: unknown provider '{}'. Available providers: {}",
                id,
                provider_ids().join(", ")
            )
        })
}

pub fn provider_ids() -> Vec<&'static str> {
    PROVIDERS.iter().map(|provider| provider.id()).collect()
}

pub(crate) fn required_api_key(configured_key: &str) -> Result<String, String> {
    let configured = configured_key.trim();
    if configured.is_empty() {
        Err(
            "Error: API key is not configured.\nPlease set one with: woman model set-key <api_key>"
                .to_string(),
        )
    } else {
        Ok(configured.to_string())
    }
}

pub(crate) fn optional_api_key(configured_key: &str) -> String {
    configured_key.trim().to_string()
}

/// Use the configured URL when present, otherwise the provider default.
pub fn resolve_api_url(provider: &dyn ModelProvider, configured_url: &str) -> String {
    let configured = configured_url.trim().trim_end_matches('/');
    if configured.is_empty() {
        provider.default_api_url().to_string()
    } else {
        configured.to_string()
    }
}

pub fn resolve_api_key(provider: &dyn ModelProvider) -> Result<String, String> {
    match secrets::get_api_key(provider.id()) {
        Ok(Some(api_key)) => provider.resolve_api_key(&api_key),
        Ok(None) => provider.resolve_api_key(""),
        Err(error) => match provider.resolve_api_key("") {
            Ok(api_key) => Ok(api_key),
            Err(_) => Err(error),
        },
    }
}

pub fn chat_completions_url(api_url: &str) -> String {
    format!("{}/chat/completions", api_url.trim_end_matches('/'))
}

pub fn models_url(api_url: &str) -> String {
    format!("{}/models", api_url.trim_end_matches('/'))
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub owned_by: String,
}

pub fn fetch_http_models(api_key: &str, api_url: &str) -> Result<Vec<ModelInfo>, String> {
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
    fn resolves_provider_ids_aliases_and_default_urls() {
        let cases = [
            ("openai", "openai", "https://api.openai.com/v1"),
            ("openai-compatible", "openai", "https://api.openai.com/v1"),
            ("deepseek", "deepseek", "https://api.deepseek.com/v1"),
            ("ollama", "ollama", "http://127.0.0.1:11434/v1"),
            (
                "opencode-go",
                "opencode-go",
                "https://opencode.ai/inference/go/openai/v1",
            ),
            ("opencode", "opencode", ""),
        ];

        for (input, id, default_url) in cases {
            let provider = resolve_provider(input).unwrap();
            assert_eq!(provider.id(), id);
            assert_eq!(provider.default_api_url(), default_url);
            assert_eq!(resolve_api_url(provider, ""), default_url);
        }

        let ollama = resolve_provider("ollama").unwrap();
        assert_eq!(
            resolve_api_url(ollama, " http://gpu:11434/v1/ "),
            "http://gpu:11434/v1"
        );
        assert!(resolve_provider("unknown").is_err());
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
        let openai = resolve_provider("openai").unwrap();
        let deepseek = resolve_provider("deepseek").unwrap();
        let ollama = resolve_provider("ollama").unwrap();
        let opencode = resolve_provider("opencode").unwrap();

        assert_eq!(openai.resolve_api_key("configured").unwrap(), "configured");
        assert_eq!(ollama.resolve_api_key("").unwrap(), "");
        assert_eq!(opencode.resolve_api_key("").unwrap(), "");
        assert!(openai.resolve_api_key("").is_err());
        assert!(deepseek.resolve_api_key("").is_err());
    }
}
