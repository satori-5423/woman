use crate::config::{self, ThinkingMode};
use crate::models::{self, Transport};
use crate::system::secrets;

pub(super) fn run() -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    let api_url = models::resolve_api_url(provider, &cfg.api_url);

    println!("Provider:     {}", provider.id());
    println!(
        "Active Model: {}",
        if cfg.active_model.is_empty() {
            "<not set>"
        } else {
            &cfg.active_model
        }
    );
    if provider.transport() == Transport::OpenCodeCli {
        println!("API URL:      <OpenCode CLI>");
    } else {
        println!("API URL:      {}", api_url);
        if !cfg.api_url.is_empty() {
            println!("  (custom override)");
        }
    }

    let stored_key = secrets::get_api_key(provider.id()).unwrap_or_else(|error| {
        eprintln!("[woman] warning: {}", error);
        None
    });
    let configured_key = stored_key.as_deref().unwrap_or("");
    if let Some(hint) = provider.credential_hint(configured_key) {
        println!("API Key:      {}", hint);
    } else {
        println!("API Key:      {}", mask_api_key(configured_key));
    }

    if provider.supports_thinking() {
        println!("Thinking:     {}", cfg.thinking.as_str());
        if cfg.thinking == ThinkingMode::Enabled {
            println!("Effort:       {}", cfg.reasoning_effort.as_str());
        }
    }
    if provider.id() == "ollama" {
        println!("Ollama Context: {}", cfg.ollama_context);
    }
    Ok(())
}

fn mask_api_key(key: &str) -> String {
    if key.is_empty() {
        return "<not set>".to_string();
    }
    let chars: Vec<char> = key.chars().collect();
    if chars.len() >= 20 {
        let head: String = chars[..4].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{}••••••••{}", head, tail)
    } else {
        "••••••••".to_string()
    }
}
