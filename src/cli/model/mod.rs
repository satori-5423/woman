mod key;
mod list;
mod set;
mod show;

use crate::config;
use crate::models;

pub fn handle(args: &[String]) -> Result<(), String> {
    let Some(subcommand) = args.get(2).map(|s| s.as_str()) else {
        print_model_help();
        return Ok(());
    };

    match subcommand {
        "list" => {
            warn_extra_args(args, 3);
            list::run()
        }
        "show" => {
            warn_extra_args(args, 3);
            show::run()
        }
        "set-provider" => {
            warn_extra_args(args, 4);
            set::set_provider(args)
        }
        "set-model" => {
            warn_extra_args(args, 4);
            set::set_model(args)
        }
        "set-key" => {
            warn_extra_args(args, 4);
            key::set_key(args)
        }
        "set-url" => {
            warn_extra_args(args, 4);
            set::set_url(args)
        }
        "set-thinking" => {
            warn_extra_args(args, 4);
            set::set_thinking(args)
        }
        "set-effort" => {
            warn_extra_args(args, 4);
            set::set_effort(args)
        }
        "set-context" => {
            warn_extra_args(args, 4);
            set::set_context(args)
        }
        "help" | "-h" | "--help" => {
            warn_extra_args(args, 3);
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
    println!("  woman model set-url <url>         Set the API base URL");
    println!("  woman model set-thinking <mode>   Set DeepSeek thinking: enabled|disabled");
    println!("  woman model set-effort <level>    Set DeepSeek reasoning effort: low|high|max");
    println!("  woman model set-context <tokens>  Set Ollama context length");
}
