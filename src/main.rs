use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::ExitCode;

use woman::cache::translations::{path_for, write};
use woman::config;
use woman::man::{args as man_args, page as manpage};
use woman::models::{self, Transport};
use woman::system::locale;
use woman::translation;
use woman::translation::formatting;

mod model_commands;

fn main() -> ExitCode {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && (args[1] == "model" || args[1] == "--model") {
        return match model_commands::handle(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }

    match run(&args) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(code as u8),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<i32, String> {
    let locale = locale::get_target_locale();
    let parsed_args = man_args::parse(&args[1..]);
    let lookup_args = man_args::lookup_args(&args[1..]);

    if args.len() == 1 {
        let err = std::process::Command::new("man").exec();
        return Err(format!("Failed to execute man: {}", err));
    }

    if locale::is_english_locale(&locale) || parsed_args.bypass {
        let err = std::process::Command::new("man").args(&lookup_args).exec();
        return Err(format!("Failed to execute man: {}", err));
    }

    let output = {
        let mut cmd = std::process::Command::new("man");
        cmd.arg("-w").args(&lookup_args);

        // Prepend fish's man directory when present. A trailing colon in
        // MANPATH appends the system default search path at that point.
        if let Some(fish_man_dir) = man_args::get_fish_man_dir() {
            let existing = std::env::var("MANPATH").unwrap_or_default();
            let new_manpath = if existing.is_empty() {
                format!("{}:", fish_man_dir.display())
            } else {
                format!("{}:{}", fish_man_dir.display(), existing)
            };
            cmd.env("MANPATH", new_manpath);
        }

        // Use LC_ALL=C to always locate the original English man page for translation.
        cmd.env("LC_ALL", "C");

        cmd.output()
    };

    let output = output.map_err(|e| format!("Error executing man -w: {}", e))?;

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
            path_for(original_path, &locale).map_err(|error| format!("Error: {}", error))?;

        if parsed_args.retranslate || !cached_path.exists() {
            if cfg.active_model.is_empty() {
                return Err(
                    "Error: Active model is not configured.\nPlease set it using: woman model set-model <model_name>"
                        .to_string(),
                );
            }
            if runtime.is_none() {
                let provider = models::resolve_provider(&cfg.provider)?;
                let api_url = models::resolve_api_url(provider, &cfg.api_url);
                let api_key = models::resolve_api_key(provider)?;
                runtime = Some((provider, api_url, api_key));
            }
            let (provider, api_url, api_key) = runtime
                .as_ref()
                .ok_or_else(|| "Error: provider configuration was not resolved".to_string())?;

            eprintln!(
                "[woman] Translating {} to {} using model {}...",
                original_path.display(),
                locale,
                cfg.active_model
            );

            let raw_content = manpage::read(original_path)
                .map_err(|error| format!("Error reading source file: {}", error))?;
            let translated_content = match provider.transport() {
                Transport::Http => translation::translate_man_page(
                    &raw_content,
                    &locale,
                    &cfg,
                    *provider,
                    api_url,
                    api_key,
                ),
                Transport::Ollama => {
                    models::ollama::translate(&cfg, &locale, &raw_content, api_url, api_key)
                        .map(|content| formatting::finalize_roff(&content))
                }
                Transport::OpenCodeCli => models::opencode::translate(&cfg, &locale, &raw_content)
                    .map(|content| formatting::finalize_roff(&content)),
            }
            .map_err(|error| format!("Error: {}", error))?;
            write(&cached_path, &translated_content)
                .map_err(|error| format!("Error writing cached translation: {}", error))?;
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
    Err(format!("Failed to execute man: {}", err))
}
