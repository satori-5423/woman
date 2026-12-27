pub mod document;
pub mod formatting;
pub mod parse;
pub mod prompt;

mod debug;
mod request;
mod response;

use reqwest::blocking::Client;

use crate::config::Config;
use crate::i18n::tr_args;
use crate::models::{self, ModelProvider, Transport};
use debug::{debug_enabled, dump_response_body};
use request::build_chat_request;
use response::read_response_body;

// Translate roff content into `locale` using the configured provider.
pub fn translate_man_page(
    content: &str,
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
) -> Result<String, String> {
    let document = document::PreparedDocument::prepare(content)?;
    if document.is_empty() {
        return Ok(formatting::insert_no_adjust(content));
    }

    let system_prompt = prompt::build_system_prompt(locale);
    let segments_json = document.request_json(locale)?;
    let user_content = prompt::build_user_prompt(content, &segments_json);

    let response = match provider.transport() {
        Transport::Http => http_chat(
            config,
            provider,
            api_url,
            api_key,
            &system_prompt,
            &user_content,
            content.len(),
        )?,
        Transport::Ollama => {
            models::ollama::chat(config, &system_prompt, &user_content, api_url, api_key)?
        }
        Transport::OpenCodeCli => models::opencode::chat(config, &system_prompt, &user_content)?,
    };

    let restored = document.apply_response(&response)?;
    Ok(formatting::insert_no_adjust(&restored))
}

fn http_chat(
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    user_content: &str,
    source_len: usize,
) -> Result<String, String> {
    let client = Client::builder()
        .user_agent(models::USER_AGENT)
        .timeout(std::time::Duration::from_secs(300))
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| tr_args("Failed to create HTTP client: {}", &[e.to_string()]))?;

    let request_body = build_chat_request(config, provider, system_prompt, user_content);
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
        .map_err(|e| tr_args("HTTP request failed: {}", &[e.to_string()]))?;
    if debug {
        eprintln!(
            "{}",
            tr_args(
                "[woman][timing] request sent: {}s",
                &[format!("{:.1}", t0.elapsed().as_secs_f64())],
            )
        );
    }

    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().unwrap_or_default();
        return Err(tr_args(
            "API returned error status ({}): {}",
            &[status.to_string(), error_text],
        ));
    }

    let body_bytes = read_response_body(response, source_len, debug)?;
    if debug {
        dump_response_body(&body_bytes, "last_response.txt");
        eprintln!(
            "{}",
            tr_args(
                "[woman][timing] response body received: {}s ({} bytes)",
                &[
                    format!("{:.1}", t0.elapsed().as_secs_f64()),
                    body_bytes.len().to_string(),
                ],
            )
        );
    }

    let translated = parse::extract_translation(&body_bytes)?;
    if debug {
        eprintln!(
            "{}",
            tr_args(
                "[woman][timing] response parsed: {}s",
                &[format!("{:.1}", t0.elapsed().as_secs_f64())],
            )
        );
    }
    Ok(translated)
}
