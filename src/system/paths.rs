use crate::i18n::tr;
use std::ffi::OsString;
use std::path::PathBuf;

const APP_NAME: &str = "woman";

pub fn resolve_dir(
    xdg_value: Option<OsString>,
    home_value: Option<OsString>,
    fallback: &str,
) -> Result<PathBuf, String> {
    if let Some(value) = xdg_value.filter(|value| !value.is_empty()) {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return Ok(path.join(APP_NAME));
        }
    }

    let home = home_value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| tr("HOME environment variable is not set"))?;
    Ok(PathBuf::from(home).join(fallback).join(APP_NAME))
}

// Return `$XDG_DATA_HOME/woman`, or `~/.local/share/woman` when unset.
pub fn data_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("HOME"),
        ".local/share",
    )
}

// Return `$XDG_CACHE_HOME/woman`, or `~/.cache/woman` when unset.
pub fn cache_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_CACHE_HOME"),
        std::env::var_os("HOME"),
        ".cache",
    )
}

// Return `$XDG_CONFIG_HOME/woman`, or `~/.config/woman` when unset.
pub fn config_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        ".config",
    )
}

// Return the configuration file path inside the config directory.
pub fn config_file() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("config.json"))
}
