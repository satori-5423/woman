use woman::config::{self, ReasoningEffort, ThinkingMode};
use woman::models;

pub fn handle(args: &[String]) -> Result<(), String> {
    let subcommand = args.get(2).map(|s| s.as_str()).unwrap_or("help");
    match subcommand {
        "list" => cmd_list_models(),
        "show" => cmd_show_config(),
        "set-model" => cmd_set_model(args),
        "set-key" => cmd_set_key(args),
        "set-url" => cmd_set_url(args),
        "set-thinking" => cmd_set_thinking(args),
        "set-effort" => cmd_set_effort(args),
        _ => {
            print_model_help();
            Ok(())
        }
    }
}

fn cmd_list_models() -> Result<(), String> {
    let cfg = config::Config::load();
    if cfg.api_key.is_empty() {
        return Err(
            "Error: API key is not configured.\nPlease set it first: woman model set-key <api_key>"
                .to_string(),
        );
    }

    let api_url = models::resolve_api_url(&cfg.api_url, &cfg.active_model);
    let provider_name = models::infer_provider_from_model(&cfg.active_model);
    let provider = models::get_provider(provider_name).ok_or_else(|| {
        format!(
            "Error: No model provider found for model '{}'.\nSupported providers: {:?}",
            cfg.active_model,
            models::list_providers()
        )
    })?;

    eprintln!("[woman] Fetching available models from {}...", api_url);
    println!("Available Models — {}:", provider.name());

    let model_list = provider
        .fetch_models(&cfg.api_key, &api_url)
        .map_err(|e| format!("Error fetching models: {}", e))?;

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
    println!("API Key:      {}", mask_api_key(&cfg.api_key));
    println!("Thinking:     {}", cfg.thinking.as_str());
    if cfg.thinking == ThinkingMode::Enabled {
        println!("Effort:       {}", cfg.reasoning_effort.as_str());
    }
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
    let value = required_value(args, "API key", "woman model set-key <api_key>")?;
    let mut cfg = config::Config::load();
    cfg.api_key = value.to_string();
    save(&cfg)?;
    println!("API key updated successfully.");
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
    cfg.reasoning_effort = effort;
    save(&cfg)?;
    println!("Reasoning effort set to: {}", cfg.reasoning_effort.as_str());
    Ok(())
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
    println!("woman model management commands:");
    println!("  woman model list                  List available models");
    println!("  woman model show                  Show current configuration");
    println!("  woman model set-model <name>      Set the active model name");
    println!("  woman model set-key <key>         Set the API key for the active model");
    println!("  woman model set-url <url>         Set the custom API base URL");
    println!(
        "  woman model set-thinking <enabled|disabled> Enable or disable thinking mode (default: disabled)"
    );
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
