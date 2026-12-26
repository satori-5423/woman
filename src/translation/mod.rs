pub mod formatting;
pub mod prompt;

mod debug;
pub mod parse;
mod request;
mod response;

use reqwest::blocking::Client;

use crate::config::Config;
use crate::models::{self, ModelProvider};
use debug::{debug_enabled, dump_response_body};
use parse::extract_translation;
use request::build_chat_request;
use response::read_response_body;

// Translate roff content into `locale` using the configured chat endpoint.
pub fn translate_man_page(
    content: &str,
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
) -> Result<String, String> {
    let client = Client::builder()
        .user_agent(models::USER_AGENT)
        .timeout(std::time::Duration::from_secs(300))
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let request_body = build_chat_request(config, provider, locale, content);
    let url = models::chat_completions_url(api_url);

    let debug = debug_enabled();
    let t0 = std::time::Instant::now();

    let mut request = client.post(&url).json(&request_body);
    if !api_key.is_empty() {
        request = request.header("Authorization", format!("Bearer {}", api_key));
    }
    for (name, value) in provider.extra_headers() {
        request = request.header(name, value);
    }
    let response = request
        .send()
        .map_err(|e| format!("HTTP request failed: {}", e))?;
    if debug {
        eprintln!(
            "[woman][timing] request sent: {:.1}s",
            t0.elapsed().as_secs_f64()
        );
    }

    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().unwrap_or_default();
        return Err(format!(
            "API returned error status ({}): {}",
            status, error_text
        ));
    }

    let body_bytes = read_response_body(response, content.len(), debug)?;
    if debug {
        dump_response_body(&body_bytes, "last_response.txt");
        eprintln!(
            "[woman][timing] response body received: {:.1}s ({} bytes)",
            t0.elapsed().as_secs_f64(),
            body_bytes.len()
        );
    }

    let translated = extract_translation(&body_bytes)?;
    let fixed = formatting::finalize_roff(&translated);
    if debug {
        eprintln!(
            "[woman][timing] translation total: {:.1}s\n",
            t0.elapsed().as_secs_f64()
        );
    }
    Ok(fixed)
}
