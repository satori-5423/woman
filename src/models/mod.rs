use serde_json::{Map, Value};

use crate::config::Config;
use crate::system::secrets;

use crate::i18n::{tr, tr_args};
pub mod api;
pub mod deepseek;
pub mod ollama;
pub mod openai;
pub mod opencode;
pub mod opencode_cli;
pub mod opencode_go;

pub use api::{ModelInfo, USER_AGENT, chat_completions_url, fetch_http_models, models_url};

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

    fn credential_hint(&self, _configured_key: &str) -> Option<String> {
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
            tr_args(
                "Error: unknown provider '{}'. Available providers: {}",
                &[id.to_string(), provider_ids().join(", ")],
            )
        })
}

pub fn provider_ids() -> Vec<&'static str> {
    PROVIDERS.iter().map(|provider| provider.id()).collect()
}

pub(crate) fn required_api_key(configured_key: &str) -> Result<String, String> {
    let configured = configured_key.trim();
    if configured.is_empty() {
        Err(tr(
            "Error: API key is not configured.\nPlease set one with: woman model set-key <api_key>",
        ))
    } else {
        Ok(configured.to_string())
    }
}

pub(crate) fn optional_api_key(configured_key: &str) -> String {
    configured_key.trim().to_string()
}

// Use the configured URL when present, otherwise the provider default.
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
