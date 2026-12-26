use crate::cache::models::write_model_list;
use crate::config;
use crate::models::{self, Transport};

pub(super) fn run() -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    let api_url = models::resolve_api_url(provider, &cfg.api_url);
    let api_key = models::resolve_api_key(provider)?;

    if provider.transport() == Transport::OpenCodeCli {
        eprintln!("[woman] Fetching available models from OpenCode CLI...");
    } else {
        eprintln!("[woman] Fetching available models from {}...", api_url);
    }
    println!("Available Models — {}:", provider.name());

    let model_list = provider
        .fetch_models(&api_key, &api_url)
        .map_err(|e| format!("Error fetching models: {}", e))?;

    let model_ids: Vec<&str> = model_list.iter().map(|model| model.id.as_str()).collect();
    if let Err(error) = write_model_list(&model_ids) {
        eprintln!("[woman] warning: could not cache model list: {}", error);
    }

    if model_list.is_empty() {
        println!("  (no models returned)");
    } else {
        for model in model_list {
            println!("  * {}", model.id);
        }
    }
    Ok(())
}
