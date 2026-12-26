use super::{ModelProvider, optional_api_key};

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
}
