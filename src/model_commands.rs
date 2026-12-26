use std::process;

use woman::config;
use woman::models;

pub fn handle(args: &[String]) {
    let subcommand = args.get(2).map(|s| s.as_str()).unwrap_or("help");
    match subcommand {
        "list" => cmd_list_models(),
        "show" => cmd_show_config(),
        "set-model" => cmd_set_model(args),
        "set-key" => cmd_set_key(args),
        "set-url" => cmd_set_url(args),
        "set-thinking" => cmd_set_thinking(args),
        "set-effort" => cmd_set_effort(args),
        _ => print_model_help(),
    }
}

fn cmd_list_models() {
    let cfg = config::Config::load();

    if cfg.api_key.is_empty() {
        eprintln!("Error: API key is not configured.");
        eprintln!("Please set it first: woman model set-key <api_key>");
        process::exit(1);
    }

    let api_url = models::resolve_api_url(&cfg.api_url, &cfg.active_model);
    let provider_name = models::infer_provider_from_model(&cfg.active_model);

    eprintln!("[woman] Fetching available models from {}...", api_url);

    match models::get_provider(provider_name) {
        Some(provider) => {
            println!("Available Models — {}:", provider.name());
            match provider.fetch_models(&cfg.api_key, &api_url) {
                Ok(model_list) => {
                    if model_list.is_empty() {
                        println!("  (no models returned)");
                    } else {
                        for m in &model_list {
                            println!("  * {}", m.id);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error fetching models: {}", e);
                    process::exit(1);
                }
            }
        }
        None => {
            eprintln!(
                "Error: No model provider found for model '{}'.",
                cfg.active_model
            );
            eprintln!("Supported providers: {:?}", models::list_providers());
            process::exit(1);
        }
    }
}

fn cmd_show_config() {
    let cfg = config::Config::load();
    let api_url = models::resolve_api_url(&cfg.api_url, &cfg.active_model);

    println!(
        "Active Model: {}",
        if cfg.active_model.is_empty() {
            "<not set>"
        } else {
            &cfg.active_model
        }
    );
    println!("API URL:      {}", api_url);
    if !cfg.api_url.is_empty() {
        println!("  (custom override)");
    }

    let masked_key = mask_api_key(&cfg.api_key);
    println!("API Key:      {}", masked_key);
    println!(
        "Thinking:     {}",
        if cfg.thinking.eq_ignore_ascii_case("enabled") {
            "enabled"
        } else {
            "disabled"
        }
    );
    if cfg.thinking.eq_ignore_ascii_case("enabled") {
        println!("Effort:       {}", cfg.reasoning_effort);
    }
}

fn cmd_set_model(args: &[String]) {
    if args.len() < 4 {
        eprintln!("Error: Please specify the model name.");
        eprintln!("Usage: woman model set-model <model_name>");
        process::exit(1);
    }
    let mut cfg = config::Config::load();
    cfg.active_model = args[3].clone();
    cfg.save().unwrap_or_else(|e| {
        eprintln!("Error saving config: {}", e);
        process::exit(1);
    });
    println!("Model updated to: {}", cfg.active_model);
}

fn cmd_set_key(args: &[String]) {
    if args.len() < 4 {
        eprintln!("Error: Please specify the API key.");
        eprintln!("Usage: woman model set-key <api_key>");
        process::exit(1);
    }
    let mut cfg = config::Config::load();
    cfg.api_key = args[3].clone();
    cfg.save().unwrap_or_else(|e| {
        eprintln!("Error saving config: {}", e);
        process::exit(1);
    });
    println!("API key updated successfully.");
}

fn cmd_set_url(args: &[String]) {
    if args.len() < 4 {
        eprintln!("Error: Please specify the API base URL.");
        eprintln!("Usage: woman model set-url <api_url>");
        process::exit(1);
    }
    let mut cfg = config::Config::load();
    cfg.api_url = args[3].clone();
    cfg.save().unwrap_or_else(|e| {
        eprintln!("Error saving config: {}", e);
        process::exit(1);
    });
    println!("API URL updated to: {}", cfg.api_url);
}

fn cmd_set_thinking(args: &[String]) {
    if args.len() < 4 {
        eprintln!("Error: Please specify 'enabled' or 'disabled'.");
        eprintln!("Usage: woman model set-thinking <enabled|disabled>");
        process::exit(1);
    }
    let value = args[3].to_ascii_lowercase();
    if value != "enabled" && value != "disabled" {
        eprintln!("Error: thinking mode must be 'enabled' or 'disabled'.");
        process::exit(1);
    }
    let mut cfg = config::Config::load();
    cfg.thinking = value;
    cfg.save().unwrap_or_else(|e| {
        eprintln!("Error saving config: {}", e);
        process::exit(1);
    });
    println!("Thinking mode set to: {}", cfg.thinking);
}

fn cmd_set_effort(args: &[String]) {
    if args.len() < 4 {
        eprintln!("Error: Please specify the reasoning effort.");
        eprintln!("Usage: woman model set-effort <low|high|max>");
        process::exit(1);
    }
    let value = args[3].to_ascii_lowercase();
    if !["low", "high", "max"].contains(&value.as_str()) {
        eprintln!("Error: effort must be one of: low, high, max.");
        process::exit(1);
    }
    let mut cfg = config::Config::load();
    cfg.reasoning_effort = value;
    cfg.save().unwrap_or_else(|e| {
        eprintln!("Error saving config: {}", e);
        process::exit(1);
    });
    println!("Reasoning effort set to: {}", cfg.reasoning_effort);
}

fn print_model_help() {
    println!("woman model management commands:");
    println!("  woman model list                  List available models");
    println!("  woman model show                  Show current configuration");
    println!("  woman model set-model <name>      Set the active model name");
    println!("  woman model set-key <key>         Set the API key for the active model");
    println!("  woman model set-url <url>         Set the custom API base URL");
    println!("  woman model set-thinking <on|off> Enable or disable thinking mode (default: off)");
    println!(
        "  woman model set-effort <e>        Set reasoning effort: low|high|max (thinking mode only)"
    );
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
