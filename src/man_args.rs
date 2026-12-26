use std::path::{Path, PathBuf};

/// Short options that consume the following argument as their value.
const MAN_SHORT_VALUE_OPTIONS: &[&str] = &[
    "-C", "-E", "-L", "-M", "-P", "-R", "-S", "-T", "-e", "-m", "-p", "-r",
];

/// Long options that consume the following argument as their value.
const MAN_LONG_VALUE_OPTIONS: &[&str] = &[
    "--config-file",
    "--encoding",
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

/// Options consumed by woman itself and omitted from the final man call.
const MAN_STRIPPED_OPTIONS: &[&str] = &["-w", "--path", "--where"];

pub fn requests_path_output(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg == "-w" || arg == "--path" || arg == "--where")
}

pub fn build_man_args(args: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];

        if MAN_STRIPPED_OPTIONS.contains(&arg.as_str()) {
            i += 1;
            continue;
        }

        if arg.starts_with("--") {
            if arg.contains('=') || !MAN_LONG_VALUE_OPTIONS.contains(&arg.as_str()) {
                result.push(arg.clone());
                i += 1;
                continue;
            }
            result.push(arg.clone());
            if let Some(value) = args.get(i + 1) {
                result.push(value.clone());
                i += 1;
            }
            i += 1;
            continue;
        }

        if arg.starts_with('-') && arg.len() > 1 {
            let first = &arg[..2];
            if MAN_SHORT_VALUE_OPTIONS.contains(&first) {
                result.push(arg.clone());
                if arg.len() == 2
                    && let Some(value) = args.get(i + 1)
                {
                    result.push(value.clone());
                    i += 1;
                }
                i += 1;
                continue;
            }
            result.push(arg.clone());
            i += 1;
            continue;
        }

        i += 1;
    }
    result
}

pub fn get_fish_man_dir() -> Option<PathBuf> {
    let candidates = ["/usr/share/fish/man", "/usr/local/share/fish/man"];
    candidates
        .iter()
        .map(Path::new)
        .find(|path| path.is_dir())
        .map(Path::to_path_buf)
}
