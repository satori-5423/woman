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
