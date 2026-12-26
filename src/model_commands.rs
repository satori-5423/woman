use std::io::Read;

use woman::cache::models::write_model_list;
use woman::config::{self, DEFAULT_OLLAMA_CONTEXT, ReasoningEffort, ThinkingMode};
use woman::models::{self, Transport};
use woman::system::secrets;

pub fn handle(args: &[String]) -> Result<(), String> {
    let Some(subcommand) = args.get(2).map(|s| s.as_str()) else {
        print_model_help();
        return Ok(());
    };

    match subcommand {
        "list" => {
            warn_extra_args(args, 3);
            cmd_list_models()
        }
        "show" => {
            warn_extra_args(args, 3);
            cmd_show_config()
        }
        "set-provider" => {
            warn_extra_args(args, 4);
            cmd_set_provider(args)
        }
        "set-model" => {
            warn_extra_args(args, 4);
            cmd_set_model(args)
        }
        "set-key" => {
            warn_extra_args(args, 4);
            cmd_set_key(args)
        }
        "clear-key" => {
            warn_extra_args(args, 3);
            cmd_clear_key()
        }
        "set-url" => {
            warn_extra_args(args, 4);
            cmd_set_url(args)
        }
        "set-thinking" => {
            warn_extra_args(args, 4);
            cmd_set_thinking(args)
        }
        "set-effort" => {
            warn_extra_args(args, 4);
            cmd_set_effort(args)
        }
        "set-context" => {
            warn_extra_args(args, 4);
            cmd_set_context(args)
        }
        "help" | "-h" | "--help" => {
            print_model_help();
            Ok(())
        }
        _ => Err(format!(
            "Error: unknown model subcommand '{}'. Run `woman model help`.",
            subcommand
        )),
    }
}

fn warn_extra_args(args: &[String], max_args: usize) {
    if args.len() > max_args {
        eprintln!(
            "[woman] warning: ignoring extra arguments: {}",
            args[max_args..].join(" ")
        );
    }
}

fn cmd_list_models() -> Result<(), String> {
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

fn cmd_show_config() -> Result<(), String> {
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

fn cmd_set_provider(args: &[String]) -> Result<(), String> {
    let value = required_value(args, "provider", "woman model set-provider <provider>")?;
    let provider = models::resolve_provider(value)?;
    let mut cfg = config::Config::load();

    if cfg.provider != provider.id() {
        cfg.provider = provider.id().to_string();
        cfg.active_model.clear();
        cfg.api_url.clear();
        cfg.thinking = ThinkingMode::default();
        cfg.reasoning_effort = ReasoningEffort::default();
        cfg.ollama_context = DEFAULT_OLLAMA_CONTEXT;
    }

    save(&cfg)?;
    println!("Provider updated to: {}", cfg.provider);
    Ok(())
}

fn cmd_set_model(args: &[String]) -> Result<(), String> {
    let value = required_value(args, "model name", "woman model set-model <model_name>")?;
    let mut cfg = config::Config::load();
    cfg.active_model = value.to_string();
    save(&cfg)?;
    println!("Model updated to: {}", cfg.active_model);
    Ok(())
}

fn cmd_set_key(args: &[String]) -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    let Some(value) = read_api_key(args)? else {
        secrets::clear_api_key(provider.id())
            .map_err(|error| format!("Error clearing API key: {}", error))?;
        println!("API key cleared.");
        return Ok(());
    };
    secrets::set_api_key(provider.id(), &value)
        .map_err(|error| format!("Error storing API key: {}", error))?;
    println!("API key stored in system keyring.");
    Ok(())
}

fn read_api_key(args: &[String]) -> Result<Option<String>, String> {
    if let Some(value) = args.get(3) {
        if !value.is_empty() {
            eprintln!(
                "[woman] warning: passing the API key as an argument exposes it in shell history; pipe it on stdin instead."
            );
        }
        return Ok((!value.is_empty()).then(|| value.clone()));
    }

    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("Error reading API key from stdin: {}", error))?;
    let key = input.trim();
    if key.is_empty() {
        Err("Error: no API key provided on stdin.".to_string())
    } else {
        Ok(Some(key.to_string()))
    }
}

fn cmd_clear_key() -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    secrets::clear_api_key(provider.id())
        .map_err(|error| format!("Error clearing API key: {}", error))?;
    println!("API key cleared.");
    Ok(())
}

fn cmd_set_url(args: &[String]) -> Result<(), String> {
    let value = required_value(args, "API base URL", "woman model set-url <api_url>")?;
    let mut cfg = config::Config::load();
    cfg.api_url = value.to_string();
    save(&cfg)?;
    println!("API URL updated to: {}", cfg.api_url);
    Ok(())
}

fn cmd_set_thinking(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        "'enabled' or 'disabled'",
        "woman model set-thinking <enabled|disabled>",
    )?;
    let thinking: ThinkingMode = value
        .parse()
        .map_err(|error| format!("Error: {}.", error))?;
    let mut cfg = config::Config::load();
    require_thinking_support(&cfg)?;
    cfg.thinking = thinking;
    save(&cfg)?;
    println!("Thinking mode set to: {}", cfg.thinking.as_str());
    Ok(())
}

fn cmd_set_effort(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        "reasoning effort",
        "woman model set-effort <low|high|max>",
    )?;
    let effort: ReasoningEffort = value
        .parse()
        .map_err(|error| format!("Error: {}.", error))?;
    let mut cfg = config::Config::load();
    require_thinking_support(&cfg)?;
    cfg.reasoning_effort = effort;
    save(&cfg)?;
    println!("Reasoning effort set to: {}", cfg.reasoning_effort.as_str());
    Ok(())
}

fn cmd_set_context(args: &[String]) -> Result<(), String> {
    let value = required_value(args, "context length", "woman model set-context <tokens>")?;
    let context: u32 = value
        .parse()
        .map_err(|_| "Error: context length must be a positive integer.".to_string())?;
    if context < 1024 {
        return Err("Error: context length must be at least 1024.".to_string());
    }

    let mut cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    if provider.id() != "ollama" {
        return Err(
            "Error: context settings are only supported by the Ollama provider.".to_string(),
        );
    }
    cfg.ollama_context = context;
    save(&cfg)?;
    println!("Ollama context set to: {}", cfg.ollama_context);
    Ok(())
}

fn require_thinking_support(cfg: &config::Config) -> Result<(), String> {
    let provider = models::resolve_provider(&cfg.provider)?;
    if provider.supports_thinking() {
        Ok(())
    } else {
        Err(format!(
            "Error: thinking settings are not supported by provider '{}'.",
            provider.id()
        ))
    }
}

fn required_value<'a>(
    args: &'a [String],
    description: &str,
    usage: &str,
) -> Result<&'a str, String> {
    args.get(3).map(String::as_str).ok_or_else(|| {
        format!(
            "Error: Please specify the {}.\nUsage: {}",
            description, usage
        )
    })
}

fn save(cfg: &config::Config) -> Result<(), String> {
    cfg.save()
        .map_err(|e| format!("Error saving config: {}", e))
}

fn print_model_help() {
    let providers = models::provider_ids().join("|");
    println!("woman model management commands:");
    println!("  woman model list                  List available models");
    println!("  woman model show                  Show current configuration");
    println!("  woman model set-provider <name>   Set provider: {providers}");
    println!("  woman model set-model <name>      Set the active model name");
    println!("  woman model set-key [key]         Store the API key (reads stdin if omitted)");
    println!("  woman model clear-key             Remove the stored API key");
    println!("  woman model set-url <url>         Set the API base URL");
    println!("  woman model set-thinking <mode>   Set DeepSeek thinking: enabled|disabled");
    println!("  woman model set-effort <level>    Set DeepSeek reasoning effort: low|high|max");
    println!("  woman model set-context <tokens>  Set Ollama context length");
}

fn mask_api_key(key: &str) -> String {
    if key.is_empty() {
        return "<not set>".to_string();
    }
    let chars: Vec<char> = key.chars().collect();
    if chars.len() > 8 {
        let head: String = chars[..4].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{}••••••••{}", head, tail)
    } else {
        "••••••••".to_string()
    }
}
