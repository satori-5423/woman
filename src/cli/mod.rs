use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;

use crate::cache::translations::{path_for, write};
use crate::config;
use crate::docs;
use crate::i18n::{tr, tr_args};
use crate::man::{args as man_args, page as manpage};
use crate::models;
use crate::system::locale;
use crate::translation;

pub mod model;

pub fn run(args: &[String]) -> Result<i32, String> {
    if let Some(first) = args.get(1).map(String::as_str) {
        if matches!(first, "-h" | "--help" | "help") {
            docs::open_help()?;
            return Ok(0);
        }
        if matches!(first, "-V" | "--version") {
            docs::print_version();
            return Ok(0);
        }
    }

    if args.len() > 1 && (args[1] == "model" || args[1] == "--model") {
        model::handle(args)?;
        return Ok(0);
    }

    run_man(args)
}

fn lookup_original_page(
    lookup_args: &[String],
    alias_lookup_args: Option<&[String]>,
) -> std::io::Result<std::process::Output> {
    let run = |fish_man_dir: Option<&Path>, args: &[String]| {
        let mut cmd = std::process::Command::new("man");
        cmd.arg("-w").args(args);
        if let Some(fish_man_dir) = fish_man_dir {
            // A trailing colon in MANPATH appends the default search path.
            let existing = std::env::var("MANPATH").unwrap_or_default();
            let new_manpath = if existing.is_empty() {
                format!("{}:", fish_man_dir.display())
            } else {
                format!("{}:{}", fish_man_dir.display(), existing)
            };
            cmd.env("MANPATH", new_manpath);
        }
        // Locate the original English man page, not a localized one.
        cmd.env("LC_ALL", "C");
        cmd.output()
    };

    let output = run(None, lookup_args)?;
    if output.status.success() {
        return Ok(output);
    }

    // Only use fish's man directory as a fallback for pages that the regular
    // man lookup cannot find. This preserves `command man` precedence for
    // pages that exist in both locations (for example, `test`).
    if let Some(fish_man_dir) = man_args::get_fish_man_dir() {
        if let Some(alias_args) = alias_lookup_args {
            let retry = run(Some(&fish_man_dir), alias_args)?;
            if retry.status.success() {
                return Ok(retry);
            }
        }
        let retry = run(Some(&fish_man_dir), lookup_args)?;
        if retry.status.success() {
            return Ok(retry);
        }
    }

    Ok(output)
}

fn run_man(args: &[String]) -> Result<i32, String> {
    let locale = locale::get_target_locale();
    let parsed_args = man_args::parse(&args[1..]);
    let lookup_args = man_args::lookup_args(&args[1..]);
    let alias_lookup_args = if args.len() == 2 {
        man_args::fish_page_alias(&args[1]).map(|alias| vec![alias.to_string()])
    } else {
        None
    };

    if args.len() == 1 {
        let err = std::process::Command::new("man").exec();
        return Err(tr_args("Failed to execute man: {}", &[err.to_string()]));
    }

    if locale::is_english_locale(&locale) || parsed_args.bypass {
        let err = std::process::Command::new("man").args(&lookup_args).exec();
        return Err(tr_args("Failed to execute man: {}", &[err.to_string()]));
    }

    let output = lookup_original_page(&lookup_args, alias_lookup_args.as_deref())
        .map_err(|e| tr_args("Error executing man -w: {}", &[e.to_string()]))?;

    if !output.status.success() {
        let _ = std::io::stderr().write_all(&output.stderr);
        let _ = std::io::stdout().write_all(&output.stdout);
        return Ok(output.status.code().unwrap_or(1));
    }

    let paths_str = String::from_utf8_lossy(&output.stdout);
    let original_paths: Vec<&str> = paths_str
        .lines()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .collect();

    if original_paths.is_empty() {
        return Ok(0);
    }

    let cfg = config::Config::load();
    let mut runtime: Option<(&'static dyn models::ModelProvider, String, String)> = None;
    let mut translated_paths = Vec::new();
    for path_str in &original_paths {
        let original_path = Path::new(path_str);
        let cached_path =
            path_for(original_path, &locale).map_err(|error| tr_args("Error: {}", &[error]))?;

        if parsed_args.retranslate || !cached_path.exists() {
            if cfg.active_model.is_empty() {
                return Err(tr(
                    "Error: Active model is not configured.\nPlease set it using: woman model set-model <model_name>",
                ));
            }
            if runtime.is_none() {
                let provider = models::resolve_provider(&cfg.provider)?;
                let api_url = models::resolve_api_url(provider, &cfg.api_url);
                let api_key = models::resolve_api_key(provider)?;
                runtime = Some((provider, api_url, api_key));
            }
            let (provider, api_url, api_key) = runtime
                .as_ref()
                .ok_or_else(|| tr("Error: provider configuration was not resolved"))?;

            eprintln!(
                "{}",
                tr_args(
                    "[woman] Translating {} to {} using model {}...",
                    &[
                        original_path.display().to_string(),
                        locale.clone(),
                        cfg.active_model.clone(),
                    ],
                )
            );

            let raw_content = manpage::read(original_path)
                .map_err(|error| tr_args("Error reading source file: {}", &[error]))?;
            let translated_content = translation::translate_man_page(
                &raw_content,
                &locale,
                &cfg,
                *provider,
                api_url,
                api_key,
            )
            .map_err(|error| tr_args("Error: {}", &[error]))?;
            write(&cached_path, &translated_content)
                .map_err(|error| tr_args("Error writing cached translation: {}", &[error]))?;
        }

        translated_paths.push(cached_path);
    }

    if parsed_args.path_only {
        for path in translated_paths {
            println!("{}", path.to_string_lossy());
        }
        return Ok(0);
    }

    // Replace the original page operands with translated file paths while
    // preserving man options.
    let mut final_args = parsed_args.forwarded;
    for path in translated_paths {
        final_args.push(path.to_string_lossy().into_owned());
    }

    let err = std::process::Command::new("man").args(&final_args).exec();
    Err(tr_args("Failed to execute man: {}", &[err.to_string()]))
}
