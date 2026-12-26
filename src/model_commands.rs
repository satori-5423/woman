use woman::config::{self, Provider, ReasoningEffort, ThinkingMode};
use woman::models;

pub fn handle(args: &[String]) -> Result<(), String> {
    let subcommand = args.get(2).map(|s| s.as_str()).unwrap_or("help");
    match subcommand {
        "list" => cmd_list_models(),
        "show" => cmd_show_config(),
        "set-provider" => cmd_set_provider(args),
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
    let api_url = models::resolve_api_url(cfg.provider, &cfg.api_url);
    let api_key = models::resolve_api_key(cfg.provider, &cfg.api_key)?;

    eprintln!("[woman] Fetching available models from {}...", api_url);
    println!(
        "Available Models — {}:",
        models::provider_name(cfg.provider)
    );

    let model_list = models::fetch_models(&api_key, &api_url)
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
    let api_url = models::resolve_api_url(cfg.provider, &cfg.api_url);

    println!("Provider:     {}", cfg.provider.as_str());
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
    if cfg.provider == Provider::OpenCodeGo && cfg.api_key.is_empty() {
        println!("API Key:      <OpenCode CLI>");
    } else {
        println!("API Key:      {}", mask_api_key(&cfg.api_key));
    }
    if cfg.provider == Provider::DeepSeek {
        println!("Thinking:     {}", cfg.thinking.as_str());
        if cfg.thinking == ThinkingMode::Enabled {
            println!("Effort:       {}", cfg.reasoning_effort.as_str());
        }
    }
    Ok(())
}

fn cmd_set_provider(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        "provider",
        "woman model set-provider <openai|deepseek|ollama|opencode-go>",
    )?;
    let provider: Provider = value
        .parse()
        .map_err(|error| format!("Error: {}.", error))?;
    let mut cfg = config::Config::load();
    if cfg.provider != provider {
        cfg.provider = provider;
        cfg.api_url.clear();
    }
    save(&cfg)?;
    println!("Provider updated to: {}", cfg.provider.as_str());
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
    require_deepseek(&cfg)?;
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
    require_deepseek(&cfg)?;
    cfg.reasoning_effort = effort;
    save(&cfg)?;
    println!("Reasoning effort set to: {}", cfg.reasoning_effort.as_str());
    Ok(())
}

fn require_deepseek(cfg: &config::Config) -> Result<(), String> {
    if cfg.provider == Provider::DeepSeek {
        Ok(())
    } else {
        Err("Error: thinking settings are only supported by the DeepSeek provider.".to_string())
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
    println!("woman model management commands:");
    println!("  woman model list                  List available models");
    println!("  woman model show                  Show current configuration");
    println!(
        "  woman model set-provider <name>   Set provider: openai|deepseek|ollama|opencode-go"
    );
    println!("  woman model set-model <name>      Set the active model name");
    println!("  woman model set-key <key>         Set the API key");
    println!("  woman model set-url <url>         Set the API base URL");
    println!("  woman model set-thinking <mode>   Set DeepSeek thinking: enabled|disabled");
    println!("  woman model set-effort <level>    Set DeepSeek reasoning effort: low|high|max");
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
