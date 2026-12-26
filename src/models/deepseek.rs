use serde_json::{Map, Value, json};

use super::{ModelProvider, required_api_key};
use crate::config::{Config, ThinkingMode};

pub struct DeepSeek;

pub static PROVIDER: DeepSeek = DeepSeek;

impl ModelProvider for DeepSeek {
    fn id(&self) -> &'static str {
        "deepseek"
    }

    fn name(&self) -> &'static str {
        "DeepSeek"
    }

    fn default_api_url(&self) -> &'static str {
        "https://api.deepseek.com/v1"
    }

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String> {
        required_api_key(configured_key)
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
}
