use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use super::ModelProvider;
use super::opencode_cli::access_token;

use crate::config::{Config, ThinkingMode};
use crate::i18n::tr;
pub struct OpenCodeGo;

pub static PROVIDER: OpenCodeGo = OpenCodeGo;

impl ModelProvider for OpenCodeGo {
    fn id(&self) -> &'static str {
        "opencode-go"
    }

    fn name(&self) -> &'static str {
        "OpenCode Go"
    }

    fn default_api_url(&self) -> &'static str {
        "https://opencode.ai/inference/go/openai/v1"
    }

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String> {
        let configured = configured_key.trim();
        if !configured.is_empty() {
            return Ok(configured.to_string());
        }

        access_token().ok_or_else(|| {
            tr(
                "Error: API key is not configured for OpenCode Go, and no active OpenCode CLI credential was found.\nSign in with OpenCode or set a key with: woman model set-key <api_key>",
            )
        })
    }

    fn credential_hint(&self, configured_key: &str) -> Option<String> {
        if !configured_key.trim().is_empty() {
            return None;
        }
        access_token().is_some().then(|| tr("<OpenCode CLI>"))
    }

    fn supports_thinking(&self) -> bool {
        true
    }

    fn extra_body(&self, config: &Config) -> Map<String, Value> {
        let mut body = Map::new();
        body.insert(
            "thinking".to_string(),
            json!({"type": config.thinking.as_str()}),
        );
        if config.thinking == ThinkingMode::Enabled {
            body.insert(
                "reasoning_effort".to_string(),
                json!(config.reasoning_effort.as_str()),
            );
        }
        body
    }

    fn extra_headers(&self) -> Vec<(&'static str, String)> {
        vec![("x-opencode-session", session_id().to_string())]
    }
}

fn session_id() -> &'static str {
    static SESSION: OnceLock<String> = OnceLock::new();
    SESSION.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        format!("woman-{}-{}", std::process::id(), nanos)
    })
}
