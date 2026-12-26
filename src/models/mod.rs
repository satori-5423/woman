use serde::{Deserialize, Serialize};

pub mod deepseek;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub owned_by: String,
}

pub trait ModelProvider {
    fn name(&self) -> &str;

    fn default_api_url(&self) -> &str;

    fn fetch_models(&self, api_key: &str, api_url: &str) -> Result<Vec<ModelInfo>, String>;
}

pub fn get_provider(name: &str) -> Option<Box<dyn ModelProvider>> {
    match name.to_lowercase().as_str() {
        "deepseek" => Some(Box::new(deepseek::DeepSeekProvider)),
        _ => None,
    }
}

pub fn list_providers() -> Vec<&'static str> {
    vec!["deepseek"]
}

/// Match a provider by name contained in the model string.
pub fn infer_provider_from_model(model: &str) -> &str {
    let lower = model.to_lowercase();
    for name in list_providers() {
        if lower.contains(name) {
            return name;
        }
    }
    "deepseek"
}

/// Use the configured URL when present, otherwise the inferred provider default.
pub fn resolve_api_url(configured_url: &str, model: &str) -> String {
    if !configured_url.is_empty() {
        return configured_url.to_string();
    }
    let provider_name = infer_provider_from_model(model);
    get_provider(provider_name)
        .map(|p| p.default_api_url().to_string())
        .unwrap_or_else(|| "https://api.deepseek.com/v1".to_string())
}
