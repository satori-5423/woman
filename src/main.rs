use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use woman::config;
use woman::gzip;
use woman::locale;
use woman::models;
use woman::translator;

mod man_args;
mod model_commands;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && (args[1] == "model" || args[1] == "--model") {
        model_commands::handle(&args);
        return;
    }

    let locale = locale::get_target_locale();

    if args.len() == 1 {
        let err = std::process::Command::new("man").exec();
        eprintln!("Failed to execute man: {}", err);
        std::process::exit(1);
    }

    if locale::is_english_locale(&locale) || locale::should_bypass_translation(&args[1..]) {
        let err = std::process::Command::new("man").args(&args[1..]).exec();
        eprintln!("Failed to execute man: {}", err);
        std::process::exit(1);
    }

    let output = {
        let mut cmd = std::process::Command::new("man");
        cmd.arg("-w").args(&args[1..]);

        // When running under fish, prepend fish's man directory to MANPATH
        // so that fish-specific man pages (e.g., builtin commands) take priority.
        // This replicates what fish's internal `man` wrapper function does.
        //
        // In man-db, a trailing colon in MANPATH inserts the system default
        // search path at that point, so "<fish>:" means "fish first, then default".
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

    let output = match output {
        Ok(out) => out,
        Err(e) => {
            eprintln!("Error executing man -w: {}", e);
            std::process::exit(1);
        }
    };

    if !output.status.success() {
        let _ = std::io::stderr().write_all(&output.stderr);
        let _ = std::io::stdout().write_all(&output.stdout);
        std::process::exit(output.status.code().unwrap_or(1));
    }

    let paths_str = String::from_utf8_lossy(&output.stdout);
    let original_paths: Vec<&str> = paths_str
        .lines()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if original_paths.is_empty() {
        std::process::exit(0);
    }

    let cfg = config::Config::load();
    if cfg.active_model.is_empty() {
        eprintln!("Error: Active model is not configured.");
        eprintln!("Please set it using: woman model set-model <model_name>");
        std::process::exit(1);
    }
    if cfg.api_key.is_empty() {
        eprintln!("Error: API key is not configured.");
        eprintln!("Please set it using: woman model set-key <api_key>");
        std::process::exit(1);
    }
    let api_url = models::resolve_api_url(&cfg.api_url, &cfg.active_model);

    let mut translated_paths = Vec::new();
    for path_str in &original_paths {
        let original_path = Path::new(path_str);
        let cached_path = match get_translated_path(original_path, &locale) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        };

        if !cached_path.exists() {
            eprintln!(
                "[woman] Translating {} to {} using model {}...",
                original_path.display(),
                locale,
                cfg.active_model
            );

            let raw_content = gzip::read_gzip_file(original_path).unwrap_or_else(|e| {
                eprintln!("Error reading source file: {}", e);
                std::process::exit(1);
            });

            let translated_content =
                translator::translate_man_page(&raw_content, &locale, &cfg, &api_url)
                    .unwrap_or_else(|e| {
                        eprintln!("Error: {}", e);
                        std::process::exit(1);
                    });

            if let Err(e) = gzip::write_gzip_file(&cached_path, &translated_content) {
                eprintln!("Error writing cached translation: {}", e);
                std::process::exit(1);
            }
        }

        translated_paths.push(cached_path);
    }

    // Ensure all cached translations have `.ad l` to prevent groff
    // from adding excessive spaces during text justification.
    for p in &translated_paths {
        if let Err(e) = translator::ensure_cached_file_has_no_adjust(p) {
            eprintln!("Warning: failed to fix up {}: {}", p.display(), e);
        }
    }

    if man_args::requests_path_output(&args[1..]) {
        for p in translated_paths {
            println!("{}", p.to_string_lossy());
        }
        std::process::exit(0);
    }

    // Build arguments for the final man invocation.
    // Keep all flags — including options that take a value (e.g. -P pager,
    // -T device, -M path) — but drop -w/--path/--where, section numbers and
    // page names, because we pass the translated file paths directly (they
    // already encode the section).
    let mut final_args = man_args::build_man_args(&args[1..]);

    for p in translated_paths {
        final_args.push(p.to_string_lossy().into_owned());
    }

    let err = std::process::Command::new("man").args(&final_args).exec();
    eprintln!("Failed to execute man: {}", err);
    std::process::exit(1);
}

fn get_translated_path(original_path: &Path, locale: &str) -> Result<PathBuf, String> {
    let woman_dir = config::get_woman_dir()?;
    let translations_dir = woman_dir.join("translations").join(locale);

    let mut components = original_path.components();
    if original_path.is_absolute() {
        components.next();
    }

    Ok(translations_dir.join(components.as_path()))
}
