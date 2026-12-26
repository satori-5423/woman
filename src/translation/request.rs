use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::prompt;
use crate::config::Config;
use crate::models::ModelProvider;

#[derive(Serialize, Deserialize)]
pub(super) struct ChatMessage {
    pub(super) role: String,
    pub(super) content: String,
}

#[derive(Serialize)]
pub(super) struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f64,
    stream: bool,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

pub(super) fn build_chat_request(
    config: &Config,
    provider: &dyn ModelProvider,
    locale: &str,
    content: &str,
) -> ChatRequest {
    ChatRequest {
        model: config.active_model.clone(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: prompt::build_system_prompt(locale),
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
        extra: provider.extra_body(config),
    }
}

#[derive(Deserialize)]
pub(super) struct ChatChoice {
    pub(super) message: ChatMessage,
}

#[derive(Deserialize)]
pub(super) struct ChatResponse {
    pub(super) choices: Vec<ChatChoice>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models;

    #[test]
    fn test_openai_compatible_request_omits_provider_fields() {
        let config = Config {
            provider: "openai".to_string(),
            active_model: "test-model".to_string(),
            ..Config::default()
        };
        let provider = models::resolve_provider("openai").unwrap();
        let req = build_chat_request(&config, provider, "zh_CN.UTF-8", ".TH TEST 1\n");
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"model\":\"test-model\""), "{}", json);
        assert!(json.contains("\"stream\":true"), "{}", json);
        assert!(!json.contains("thinking"), "{}", json);
        assert!(!json.contains("reasoning_effort"), "{}", json);
    }

    #[test]
    fn test_deepseek_request_includes_thinking_fields() {
        use crate::config::{ReasoningEffort, ThinkingMode};

        let config = Config {
            provider: "deepseek".to_string(),
            active_model: "deepseek-test".to_string(),
            thinking: ThinkingMode::Enabled,
            reasoning_effort: ReasoningEffort::High,
            ..Config::default()
        };
        let provider = models::resolve_provider("deepseek").unwrap();
        let req = build_chat_request(&config, provider, "zh_CN.UTF-8", ".TH TEST 1\n");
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
        let req = build_chat_request(&config, provider, "zh_CN.UTF-8", ".TH TEST 1\n");
        let json = serde_json::to_string(&req).unwrap();
        assert!(
            json.contains("\"thinking\":{\"type\":\"disabled\"}"),
            "{}",
            json
        );
        assert!(!json.contains("reasoning_effort"), "{}", json);
    }
}
