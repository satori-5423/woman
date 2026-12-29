pub mod document;
pub mod formatting;
pub mod parse;
pub mod prompt;

mod debug;
mod request;
mod response;

use std::collections::{BTreeMap, HashMap};

use reqwest::blocking::Client;

use crate::config::Config;
use crate::i18n::{tr, tr_args};
use crate::models::{self, ModelProvider, Transport};
use debug::{debug_enabled, dump_response_body};
use request::build_chat_request;
use response::read_response_body;

// Keep each request well inside typical model context and output limits.
const MAX_CHUNK_BYTES: usize = 100_000;

enum ChunkError {
    Request(String),
    Response(String),
}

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
    let mut translations = HashMap::new();
    let mut glossary = BTreeMap::new();
    for chunk in document.chunks(MAX_CHUNK_BYTES) {
        let batch = translate_chunk(
            &document,
            chunk.start,
            chunk.end,
            locale,
            config,
            provider,
            api_url,
            api_key,
            &system_prompt,
            &mut glossary,
        )?;
        translations.extend(batch);
    }

    let restored = document.render(translations);
    Ok(formatting::insert_no_adjust(&restored))
}

fn merge_glossary(glossary: &mut BTreeMap<String, String>, updates: BTreeMap<String, String>) {
    for (source, target) in updates {
        glossary.entry(source).or_insert(target);
    }
}

#[allow(clippy::too_many_arguments)]
fn translate_chunk(
    document: &document::PreparedDocument,
    start: usize,
    end: usize,
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    glossary: &mut BTreeMap<String, String>,
) -> Result<HashMap<usize, Option<String>>, String> {
    if end - start == 1 {
        return translate_single_segment(
            document,
            start,
            locale,
            config,
            provider,
            api_url,
            api_key,
            system_prompt,
            None,
            glossary,
        );
    }

    match translate_chunk_once(
        document,
        start,
        end,
        locale,
        config,
        provider,
        api_url,
        api_key,
        system_prompt,
        None,
        glossary,
    ) {
        Ok(parsed) if parsed.errors.is_empty() => {
            merge_glossary(glossary, parsed.glossary);
            Ok(parsed.translations)
        }
        Ok(parsed) => {
            merge_glossary(glossary, parsed.glossary);
            let mut translations = parsed.translations;
            translations.extend(translate_invalid_segments(
                document,
                &parsed.errors,
                locale,
                config,
                provider,
                api_url,
                api_key,
                system_prompt,
                glossary,
            )?);
            Ok(translations)
        }
        Err(ChunkError::Request(error)) => Err(error),
        Err(ChunkError::Response(_)) => {
            let middle = start + (end - start) / 2;
            let mut translations = translate_chunk(
                document,
                start,
                middle,
                locale,
                config,
                provider,
                api_url,
                api_key,
                system_prompt,
                glossary,
            )?;
            translations.extend(translate_chunk(
                document,
                middle,
                end,
                locale,
                config,
                provider,
                api_url,
                api_key,
                system_prompt,
                glossary,
            )?);
            Ok(translations)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn translate_invalid_segments(
    document: &document::PreparedDocument,
    errors: &[document::ChunkSegmentError],
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    glossary: &mut BTreeMap<String, String>,
) -> Result<HashMap<usize, Option<String>>, String> {
    if errors.len() == 1 {
        return translate_single_segment(
            document,
            errors[0].id,
            locale,
            config,
            provider,
            api_url,
            api_key,
            system_prompt,
            Some(&errors[0].feedback),
            glossary,
        );
    }

    let ids: Vec<usize> = errors.iter().map(|error| error.id).collect();
    let feedback = errors
        .iter()
        .map(|error| format!("Segment {} failed validation: {}", error.id, error.feedback))
        .collect::<Vec<_>>()
        .join("\n");
    let source = document.source_for_ids(&ids, MAX_CHUNK_BYTES);
    let segments_json = document.request_json_ids(locale, &ids)?;
    let glossary_json = glossary_json(glossary)?;
    let user_content =
        prompt::build_retry_user_prompt(&source, &segments_json, &glossary_json, &feedback);
    let response = request_model(
        config,
        provider,
        api_url,
        api_key,
        system_prompt,
        &user_content,
        source.len(),
    )?;

    match document.parse_response_ids(&response, &ids) {
        Ok(parsed) => {
            merge_glossary(glossary, parsed.glossary);
            let mut translations = parsed.translations;
            for error in parsed.errors {
                translations.extend(translate_single_segment(
                    document,
                    error.id,
                    locale,
                    config,
                    provider,
                    api_url,
                    api_key,
                    system_prompt,
                    Some(&error.feedback),
                    glossary,
                )?);
            }
            Ok(translations)
        }
        Err(_) => {
            let mut translations = HashMap::new();
            for error in errors {
                translations.extend(translate_single_segment(
                    document,
                    error.id,
                    locale,
                    config,
                    provider,
                    api_url,
                    api_key,
                    system_prompt,
                    Some(&error.feedback),
                    glossary,
                )?);
            }
            Ok(translations)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn translate_single_segment(
    document: &document::PreparedDocument,
    id: usize,
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    initial_feedback: Option<&str>,
    glossary: &mut BTreeMap<String, String>,
) -> Result<HashMap<usize, Option<String>>, String> {
    let mut feedback = initial_feedback.map(str::to_string);
    let mut last_error = None;
    for _ in 0..3 {
        match translate_chunk_once(
            document,
            id,
            id + 1,
            locale,
            config,
            provider,
            api_url,
            api_key,
            system_prompt,
            feedback.as_deref(),
            glossary,
        ) {
            Ok(parsed) if parsed.errors.is_empty() => {
                merge_glossary(glossary, parsed.glossary);
                return Ok(parsed.translations);
            }
            Ok(parsed) => {
                let error = parsed.errors.into_iter().next().unwrap();
                last_error = Some(error.message);
                feedback = Some(error.feedback);
            }
            Err(ChunkError::Request(error)) => return Err(error),
            Err(ChunkError::Response(error)) => {
                last_error = Some(error);
                feedback = Some(
                    "the previous response could not be parsed as valid JSON; return only the requested JSON object".to_string(),
                );
            }
        }
    }
    Err(last_error.unwrap_or_else(|| tr("empty response")))
}

#[allow(clippy::too_many_arguments)]
fn translate_chunk_once(
    document: &document::PreparedDocument,
    start: usize,
    end: usize,
    locale: &str,
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    feedback: Option<&str>,
    glossary: &BTreeMap<String, String>,
) -> Result<document::ChunkTranslations, ChunkError> {
    let chunk = document.chunk_for(start, end, MAX_CHUNK_BYTES);
    let segments_json = document
        .request_json_range(locale, start, end)
        .map_err(ChunkError::Request)?;
    let glossary_json = glossary_json(glossary).map_err(ChunkError::Request)?;
    let user_content = match feedback {
        Some(feedback) => {
            prompt::build_retry_user_prompt(&chunk.source, &segments_json, &glossary_json, feedback)
        }
        None if glossary_json.is_empty() => {
            prompt::build_user_prompt(&chunk.source, &segments_json)
        }
        None => {
            prompt::build_user_prompt_with_glossary(&chunk.source, &segments_json, &glossary_json)
        }
    };

    let response = request_model(
        config,
        provider,
        api_url,
        api_key,
        system_prompt,
        &user_content,
        chunk.source.len(),
    )
    .map_err(ChunkError::Request)?;
    document
        .parse_response_chunk(&response, start, end)
        .map_err(ChunkError::Response)
}

fn glossary_json(glossary: &BTreeMap<String, String>) -> Result<String, String> {
    if glossary.is_empty() {
        Ok(String::new())
    } else {
        serde_json::to_string(glossary).map_err(|error| {
            tr_args(
                "Failed to serialize translation request: {}",
                &[error.to_string()],
            )
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn request_model(
    config: &Config,
    provider: &dyn ModelProvider,
    api_url: &str,
    api_key: &str,
    system_prompt: &str,
    user_content: &str,
    source_len: usize,
) -> Result<String, String> {
    match provider.transport() {
        Transport::Http => http_chat(
            config,
            provider,
            api_url,
            api_key,
            system_prompt,
            user_content,
            source_len,
        ),
        Transport::Ollama => {
            models::ollama::chat(config, system_prompt, user_content, api_url, api_key)
        }
        Transport::OpenCodeCli => models::opencode::chat(config, system_prompt, user_content),
    }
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
