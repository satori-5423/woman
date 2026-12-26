use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    pub active_model: String,
    pub api_key: String,
    pub api_url: String,
}

impl Config {
    /// Load the config file, returning defaults if it is missing or unreadable.
    pub fn load() -> Self {
        let default_config = Config::default();

        let Ok(path) = get_config_path() else {
            return default_config;
        };
        if !path.exists() {
            return default_config;
        }

        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) => {
                eprintln!(
                    "[woman] Warning: could not read config {}: {}",
                    path.display(),
                    error
                );
                return default_config;
            }
        };

        match serde_json::from_str::<Config>(&content) {
            Ok(config) => config,
            Err(error) => {
                eprintln!(
                    "[woman] Warning: config {} is invalid: {}",
                    path.display(),
                    error
                );
                default_config
            }
        }
    }

    /// Write atomically and restrict permissions to the owner because the file
    /// contains the API key.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&get_config_path()?)
    }

    fn save_to(&self, path: &Path) -> Result<(), String> {
        let parent = path
            .parent()
            .ok_or_else(|| format!("Config path has no parent: {}", path.display()))?;
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create config directory {}: {}",
                parent.display(),
                e
            )
        })?;

        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;
        let temp_path = temporary_path(path);

        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&temp_path).map_err(|e| {
            format!(
                "Failed to create temporary config file {}: {}",
                temp_path.display(),
                e
            )
        })?;

        let write_result = file
            .write_all(content.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|e| format!("Failed to write config file: {}", e));
        drop(file);

        if let Err(error) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(error);
        }

        if let Err(error) = fs::rename(&temp_path, path) {
            let _ = fs::remove_file(&temp_path);
            return Err(format!(
                "Failed to move config file into place at {}: {}",
                path.display(),
                error
            ));
        }

        Ok(())
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    path.with_file_name(format!(
        ".{}.{}.{}.tmp",
        path.file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        std::process::id(),
        suffix
    ))
}

/// Return `$XDG_DATA_HOME/woman`, or `~/.local/share/woman` when unset.
pub fn get_woman_dir() -> Result<PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return Ok(PathBuf::from(xdg).join("woman"));
    }
    let home =
        std::env::var("HOME").map_err(|_| "HOME environment variable is not set".to_string())?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("woman"))
}

fn get_config_path() -> Result<PathBuf, String> {
    Ok(get_woman_dir()?.join("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let cfg = Config {
            active_model: "test-model".to_string(),
            api_key: "k".to_string(),
            api_url: "https://example.invalid/v1".to_string(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn test_ignores_removed_legacy_fields() {
        let cfg: Config = serde_json::from_str(
            r#"{"active_model":"test-model","api_key":"k","api_url":"","thinking":"enabled","reasoning_effort":"high"}"#,
        )
        .unwrap();
        assert_eq!(cfg.active_model, "test-model");
        assert_eq!(cfg.api_key, "k");
        assert!(cfg.api_url.is_empty());
    }

    #[test]
    fn test_save_is_atomic_and_private() {
        let root = std::env::temp_dir().join(format!(
            "woman-config-test-{}-{}",
            std::process::id(),
            "save"
        ));
        let path = root.join("config.json");
        let _ = fs::remove_dir_all(&root);

        let cfg = Config {
            active_model: "test-model".to_string(),
            api_key: "secret".to_string(),
            api_url: "https://example.invalid/v1".to_string(),
        };
        cfg.save_to(&path).unwrap();

        let saved: Config = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved, cfg);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        fs::remove_dir_all(&root).unwrap();
    }
}
