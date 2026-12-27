use crate::config::{self, ThinkingMode};
use crate::i18n::{tr, tr_args};
use crate::models::{self, Transport};
use crate::system::secrets;

pub(super) fn run() -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    let api_url = models::resolve_api_url(provider, &cfg.api_url);

    println!(
        "{}",
        tr_args("Provider:     {}", &[provider.id().to_string()])
    );
    println!(
        "{}",
        tr_args(
            "Active Model: {}",
            &[if cfg.active_model.is_empty() {
                tr("<not set>")
            } else {
                cfg.active_model.clone()
            }],
        )
    );
    if provider.transport() == Transport::OpenCodeCli {
        println!("{}", tr("API URL:      <OpenCode CLI>"));
    } else {
        println!(
            "{}",
            tr_args("API URL:      {}", std::slice::from_ref(&api_url))
        );
        if !cfg.api_url.is_empty() {
            println!("  {}", tr("(custom override)"));
        }
    }

    let stored_key = secrets::get_api_key(provider.id()).unwrap_or_else(|error| {
        eprintln!("{}", tr_args("[woman] warning: {}", &[error]));
        None
    });
    let configured_key = stored_key.as_deref().unwrap_or("");
    if let Some(hint) = provider.credential_hint(configured_key) {
        println!("{}", tr_args("API Key:      {}", &[hint]));
    } else {
        let key = mask_api_key(configured_key);
        println!("{}", tr_args("API Key:      {}", &[key]));
    }

    if provider.supports_thinking() {
        println!("{}", tr_args("Thinking:     {}", &[cfg.thinking.display()]));
        if cfg.thinking == ThinkingMode::Enabled {
            println!(
                "{}",
                tr_args("Effort:       {}", &[cfg.reasoning_effort.display()])
            );
        }
    }
    if provider.id() == "ollama" {
        println!(
            "{}",
            tr_args("Ollama Context: {}", &[cfg.ollama_context.to_string()])
        );
    }
    Ok(())
}

fn mask_api_key(key: &str) -> String {
    if key.is_empty() {
        return tr("<not set>");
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
