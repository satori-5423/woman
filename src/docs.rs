use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::i18n::tr_args;
use crate::system::locale::is_chinese_locale;
use crate::system::{files, locale, paths};
use crate::translation::formatting;

const HELP_EN: &str = include_str!("../docs/man/woman.en.1");
const HELP_ZH: &str = include_str!("../docs/man/woman.zh_CN.1");

// Print the version of the binary.
pub fn print_version() {
    println!("woman {}", env!("CARGO_PKG_VERSION"));
}

// Open the built-in localized manual page with man(1).
pub fn open_help() -> Result<(), String> {
    let locale = locale::get_target_locale();
    let (file_name, source) = if is_chinese_locale(&locale) {
        ("woman.zh_CN.1", HELP_ZH)
    } else {
        ("woman.en.1", HELP_EN)
    };

    let path = paths::cache_dir()?.join("docs").join(file_name);
    let content = formatting::finalize_roff(source);
    files::write_atomic(&path, content.as_bytes(), false)?;

    let error = Command::new("man").arg("-l").arg(&path).exec();
    Err(tr_args("Failed to execute man: {}", &[error.to_string()]))
}
