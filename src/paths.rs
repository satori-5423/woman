use std::ffi::OsString;
use std::path::PathBuf;

const APP_NAME: &str = "woman";

fn resolve_dir(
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
        .ok_or_else(|| "HOME environment variable is not set".to_string())?;
    Ok(PathBuf::from(home).join(fallback).join(APP_NAME))
}

/// Return `$XDG_DATA_HOME/woman`, or `~/.local/share/woman` when unset.
pub fn data_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("HOME"),
        ".local/share",
    )
}

/// Return `$XDG_CACHE_HOME/woman`, or `~/.cache/woman` when unset.
pub fn cache_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_CACHE_HOME"),
        std::env::var_os("HOME"),
        ".cache",
    )
}

/// Return `$XDG_CONFIG_HOME/woman`, or `~/.config/woman` when unset.
pub fn config_dir() -> Result<PathBuf, String> {
    resolve_dir(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        ".config",
    )
}

/// Return the configuration file path inside the config directory.
pub fn config_file() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_absolute_xdg_directory() {
        let path = resolve_dir(
            Some(OsString::from("/tmp/data")),
            Some(OsString::from("/home/user")),
            ".local/share",
        )
        .unwrap();
        assert_eq!(path, PathBuf::from("/tmp/data/woman"));
    }

    #[test]
    fn falls_back_to_home_directory() {
        let cache = resolve_dir(None, Some(OsString::from("/home/user")), ".cache").unwrap();
        assert_eq!(cache, PathBuf::from("/home/user/.cache/woman"));

        let config = resolve_dir(None, Some(OsString::from("/home/user")), ".config").unwrap();
        assert_eq!(config, PathBuf::from("/home/user/.config/woman"));
    }

    #[test]
    fn ignores_empty_and_relative_xdg_directories() {
        for value in [OsString::new(), OsString::from("relative/path")] {
            let path = resolve_dir(
                Some(value),
                Some(OsString::from("/home/user")),
                ".local/share",
            )
            .unwrap();
            assert_eq!(path, PathBuf::from("/home/user/.local/share/woman"));
        }
    }

    #[test]
    fn fails_without_xdg_or_home() {
        assert!(resolve_dir(None, None, ".cache").is_err());
    }
}
