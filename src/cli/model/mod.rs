mod key;
mod list;
mod set;
mod show;

use crate::config;
use crate::docs;
use crate::i18n::tr_args;

pub fn handle(args: &[String]) -> Result<(), String> {
    let Some(subcommand) = args.get(2).map(|s| s.as_str()) else {
        docs::open_help()?;
        return Ok(());
    };

    if subcommand == "help"
        || args[2..]
            .iter()
            .take_while(|arg| arg.as_str() != "--")
            .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        docs::open_help()?;
        return Ok(());
    }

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
        _ => Err(tr_args(
            "Error: unknown model subcommand '{}'. Run `woman model help`.",
            &[subcommand.to_string()],
        )),
    }
}

fn warn_extra_args(args: &[String], max_args: usize) {
    if args.len() > max_args {
        eprintln!(
            "{}",
            tr_args(
                "[woman] warning: ignoring extra arguments: {}",
                &[args[max_args..].join(" ")],
            )
        );
    }
}

fn required_value<'a>(
    args: &'a [String],
    description: &str,
    usage: &str,
) -> Result<&'a str, String> {
    args.get(3).map(String::as_str).ok_or_else(|| {
        tr_args(
            "Error: Please specify the {}.\nUsage: {}",
            &[description.to_string(), usage.to_string()],
        )
    })
}

fn save(cfg: &config::Config) -> Result<(), String> {
    cfg.save()
        .map_err(|e| tr_args("Error saving config: {}", std::slice::from_ref(&e)))
}
