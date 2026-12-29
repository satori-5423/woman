use std::path::{Path, PathBuf};

const SHORT_VALUE_OPTIONS: &[char] = &[
    'C', 'E', 'L', 'M', 'P', 'R', 'S', 'T', 'e', 'm', 'p', 'r', 's',
];

const LONG_VALUE_OPTIONS: &[&str] = &[
    "--config-file",
    "--encoding",
    "--extension",
    "--locale",
    "--manpath",
    "--pager",
    "--preprocessor",
    "--prompt",
    "--recode",
    "--sections",
    "--systems",
    "--troff-device",
];

const BYPASS_SHORT_OPTIONS: &[char] = &['?', 'h', 'V', 'k', 'f', 'K', 'l'];

const BYPASS_LONG_OPTIONS: &[&str] = &[
    "--apropos",
    "--global-apropos",
    "--help",
    "--local-file",
    "--usage",
    "--version",
    "--whatis",
];

const PATH_SHORT_OPTIONS: &[char] = &['w'];

const PATH_LONG_OPTIONS: &[&str] = &["--location", "--path", "--where"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedArgs {
    pub forwarded: Vec<String>,
    pub bypass: bool,
    pub path_only: bool,
    pub retranslate: bool,
}

pub fn lookup_args(args: &[String]) -> Vec<String> {
    let mut result = Vec::with_capacity(args.len());
    let mut end_of_options = false;

    for arg in args {
        if !end_of_options && arg == "--" {
            end_of_options = true;
            result.push(arg.clone());
            continue;
        }
        if !end_of_options && arg == "--retranslate" {
            continue;
        }
        result.push(arg.clone());
    }

    result
}

pub fn parse(args: &[String]) -> ParsedArgs {
    let mut parsed = ParsedArgs::default();
    let mut i = 0;
    let mut end_of_options = false;

    while i < args.len() {
        let arg = &args[i];

        if end_of_options {
            i += 1;
            continue;
        }

        if arg == "--retranslate" {
            parsed.retranslate = true;
            i += 1;
            continue;
        }

        if arg == "--" {
            parsed.forwarded.push(arg.clone());
            end_of_options = true;
            i += 1;
            continue;
        }

        if arg.starts_with("--") {
            let name = arg.split('=').next().unwrap_or(arg);
            let is_path = PATH_LONG_OPTIONS.contains(&name);
            parsed.bypass |= BYPASS_LONG_OPTIONS.contains(&name);
            parsed.path_only |= is_path;

            if !is_path {
                parsed.forwarded.push(arg.clone());
            }

            if LONG_VALUE_OPTIONS.contains(&name)
                && !arg.contains('=')
                && let Some(value) = args.get(i + 1)
            {
                parsed.forwarded.push(value.clone());
                i += 1;
            }

            i += 1;
            continue;
        }

        if arg.starts_with('-') && arg.len() > 1 {
            let mut kept = String::new();
            let mut consumes_next = false;
            let chars: Vec<char> = arg[1..].chars().collect();
            let mut pos = 0;

            while pos < chars.len() {
                let option = chars[pos];

                parsed.bypass |= BYPASS_SHORT_OPTIONS.contains(&option);
                if PATH_SHORT_OPTIONS.contains(&option) {
                    parsed.path_only = true;
                } else {
                    kept.push(option);
                }

                if SHORT_VALUE_OPTIONS.contains(&option) {
                    if pos + 1 < chars.len() {
                        kept.extend(&chars[pos + 1..]);
                    } else {
                        consumes_next = true;
                    }
                    break;
                }

                pos += 1;
            }

            if !kept.is_empty() {
                parsed.forwarded.push(format!("-{kept}"));
            }
            if consumes_next && let Some(value) = args.get(i + 1) {
                parsed.forwarded.push(value.clone());
                i += 1;
            }

            i += 1;
            continue;
        }

        i += 1;
    }

    parsed
}

// Map fish builtin aliases the same way fish's man wrapper does.
pub fn fish_page_alias(page: &str) -> Option<&'static str> {
    match page {
        "!" => Some("not"),
        "." => Some("source"),
        ":" => Some("true"),
        "[" => Some("test"),
        "{" => Some("begin"),
        _ => None,
    }
}

pub fn get_fish_man_dir() -> Option<PathBuf> {
    if !launched_from_fish() {
        return None;
    }

    [
        "/usr/share/fish/man",
        "/usr/local/share/fish/man",
        "/opt/homebrew/share/fish/man",
    ]
    .iter()
    .map(Path::new)
    .find(|path| path.is_dir())
    .map(Path::to_path_buf)
}

#[cfg(target_os = "linux")]
fn launched_from_fish() -> bool {
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return false;
    };
    let Some(after_name) = stat.rsplit_once(')').map(|(_, rest)| rest.trim_start()) else {
        return false;
    };
    let Some(parent_pid) = after_name.split_whitespace().nth(1) else {
        return false;
    };
    std::fs::read_to_string(format!("/proc/{parent_pid}/comm"))
        .map(|name| name.trim() == "fish")
        .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn launched_from_fish() -> bool {
    false
}
