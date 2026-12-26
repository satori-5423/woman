use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

pub const USER_AGENT: &str = concat!("woman/", env!("CARGO_PKG_VERSION"));

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub owned_by: String,
}

pub fn chat_completions_url(api_url: &str) -> String {
    format!("{}/chat/completions", api_url.trim_end_matches('/'))
}

pub fn models_url(api_url: &str) -> String {
    format!("{}/models", api_url.trim_end_matches('/'))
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
}
