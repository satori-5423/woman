use crate::config::{self, DEFAULT_OLLAMA_CONTEXT, ReasoningEffort, ThinkingMode};
use crate::i18n::{tr, tr_args};
use crate::models;

use super::{required_value, save};

pub(super) fn set_provider(args: &[String]) -> Result<(), String> {
    let value = required_value(args, &tr("provider"), "woman model set-provider <provider>")?;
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
    println!(
        "{}",
        tr_args("Provider updated to: {}", &[cfg.provider.clone()])
    );
    Ok(())
}

pub(super) fn set_model(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        &tr("model name"),
        "woman model set-model <model_name>",
    )?;
    let mut cfg = config::Config::load();
    cfg.active_model = value.to_string();
    save(&cfg)?;
    if cfg.active_model.is_empty() {
        println!("{}", tr("Model cleared."));
    } else {
        println!(
            "{}",
            tr_args("Model updated to: {}", &[cfg.active_model.clone()])
        );
    }
    Ok(())
}

pub(super) fn set_url(args: &[String]) -> Result<(), String> {
    let value = required_value(args, &tr("API base URL"), "woman model set-url <api_url>")?;
    let mut cfg = config::Config::load();
    cfg.api_url = value.to_string();
    save(&cfg)?;
    if cfg.api_url.is_empty() {
        println!("{}", tr("API URL reset to provider default."));
    } else {
        println!(
            "{}",
            tr_args("API URL updated to: {}", &[cfg.api_url.clone()])
        );
    }
    Ok(())
}

pub(super) fn set_thinking(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        &tr("'enabled' or 'disabled'"),
        "woman model set-thinking <enabled|disabled>",
    )?;
    let thinking: ThinkingMode = value
        .parse()
        .map_err(|error| tr_args("Error: {}.", &[error]))?;
    let mut cfg = config::Config::load();
    require_thinking_support(&cfg)?;
    cfg.thinking = thinking;
    save(&cfg)?;
    println!(
        "{}",
        tr_args("Thinking mode set to: {}", &[cfg.thinking.display()])
    );
    Ok(())
}

pub(super) fn set_effort(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        &tr("reasoning effort"),
        "woman model set-effort <low|high|max>",
    )?;
    let effort: ReasoningEffort = value
        .parse()
        .map_err(|error| tr_args("Error: {}.", &[error]))?;
    let mut cfg = config::Config::load();
    require_thinking_support(&cfg)?;
    cfg.reasoning_effort = effort;
    save(&cfg)?;
    println!(
        "{}",
        tr_args(
            "Reasoning effort set to: {}",
            &[cfg.reasoning_effort.display()]
        )
    );
    Ok(())
}

pub(super) fn set_context(args: &[String]) -> Result<(), String> {
    let value = required_value(
        args,
        &tr("context length"),
        "woman model set-context <tokens>",
    )?;
    let context: u32 = value
        .parse()
        .map_err(|_| tr("Error: context length must be a positive integer."))?;
    if context < 1024 {
        return Err(tr("Error: context length must be at least 1024."));
    }

    let mut cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    if provider.id() != "ollama" {
        return Err(tr(
            "Error: context settings are only supported by the Ollama provider.",
        ));
    }
    cfg.ollama_context = context;
    save(&cfg)?;
    println!(
        "{}",
        tr_args(
            "Ollama context set to: {}",
            &[cfg.ollama_context.to_string()]
        )
    );
    Ok(())
}

fn require_thinking_support(cfg: &config::Config) -> Result<(), String> {
    let provider = models::resolve_provider(&cfg.provider)?;
    if provider.supports_thinking() {
        Ok(())
    } else {
        Err(tr_args(
            "Error: thinking settings are not supported by provider '{}'.",
            &[provider.id().to_string()],
        ))
    }
}
