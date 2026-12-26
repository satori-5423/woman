use super::{ModelProvider, required_api_key};

pub struct OpenAi;

pub static PROVIDER: OpenAi = OpenAi;

impl ModelProvider for OpenAi {
    fn id(&self) -> &'static str {
        "openai"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["openai-compatible"]
    }

    fn name(&self) -> &'static str {
        "OpenAI-compatible"
    }

    fn default_api_url(&self) -> &'static str {
        "https://api.openai.com/v1"
    }

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String> {
        required_api_key(configured_key)
    }
}
