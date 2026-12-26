use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::paths;
use crate::secrets;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThinkingMode {
    Enabled,
    #[default]
    Disabled,
}

impl ThinkingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }
}

impl FromStr for ThinkingMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "enabled" => Ok(Self::Enabled),
            "disabled" => Ok(Self::Disabled),
            _ => Err("thinking mode must be 'enabled' or 'disabled'".to_string()),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    #[default]
    Low,
    High,
    Max,
}

impl ReasoningEffort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
            Self::Max => "max",
        }
    }
}

impl FromStr for ReasoningEffort {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "high" => Ok(Self::High),
            "max" => Ok(Self::Max),
            _ => Err("effort must be one of: low, high, max".to_string()),
        }
    }
}

pub const DEFAULT_OLLAMA_CONTEXT: u32 = 16_384;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Config {
    #[serde(default = "default_provider")]
    pub provider: String,
    pub active_model: String,
    pub api_url: String,
    /// DeepSeek-specific thinking mode.
    #[serde(default)]
    pub thinking: ThinkingMode,
    /// DeepSeek-specific reasoning effort, used only when thinking is enabled.
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    /// Ollama context window size.
    #[serde(default = "default_ollama_context")]
    pub ollama_context: u32,
}

fn default_provider() -> String {
    "openai".to_string()
}

fn default_ollama_context() -> u32 {
    DEFAULT_OLLAMA_CONTEXT
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            active_model: String::new(),
            api_url: String::new(),
            thinking: ThinkingMode::default(),
            reasoning_effort: ReasoningEffort::default(),
            ollama_context: default_ollama_context(),
        }
    }
}

impl Config {
    /// Load the config file, creating a default one if it does not exist.
    pub fn load() -> Self {
        let default_config = Config::default();

        let path = match get_config_path() {
            Ok(path) => path,
            Err(error) => {
                eprintln!(
                    "[woman] Warning: could not determine config path: {}",
                    error
                );
                return default_config;
            }
        };
        if !path.exists() {
            if let Err(error) = default_config.save_to(&path) {
                eprintln!(
                    "[woman] Warning: could not create config {}: {}",
                    path.display(),
                    error
                );
            }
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

        let value: serde_json::Value = match serde_json::from_str(&content) {
            Ok(value) => value,
            Err(error) => {
                eprintln!(
                    "[woman] Warning: config {} is invalid: {}",
                    path.display(),
                    error
                );
                return default_config;
            }
        };
        let legacy_key = value
            .get("api_key")
            .and_then(|key| key.as_str())
            .filter(|key| !key.is_empty())
            .map(str::to_string);

        let config: Config = match serde_json::from_value(value) {
            Ok(config) => config,
            Err(error) => {
                eprintln!(
                    "[woman] Warning: config {} is invalid: {}",
                    path.display(),
                    error
                );
                return default_config;
            }
        };

        if let Some(legacy_key) = legacy_key {
            match secrets::set_api_key(&config.provider, &legacy_key) {
                Ok(()) => match config.save_to(&path) {
                    Ok(()) => eprintln!("[woman] API key moved to system keyring."),
                    Err(error) => eprintln!(
                        "[woman] Warning: API key stored in system keyring, but could not remove it from {}: {}",
                        path.display(),
                        error
                    ),
                },
                Err(error) => eprintln!(
                    "[woman] Warning: could not move the plaintext API key from {} to the system keyring: {}. Use `woman model set-key` to store it again.",
                    path.display(),
                    error
                ),
            }
        }

        config
    }

    /// Write atomically with owner-only permissions.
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

fn get_config_path() -> Result<PathBuf, String> {
    paths::config_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let cfg = Config {
            provider: "deepseek".to_string(),
            active_model: "test-model".to_string(),
            api_url: "https://example.invalid/v1".to_string(),
            thinking: ThinkingMode::Enabled,
            reasoning_effort: ReasoningEffort::High,
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn test_loads_existing_config_without_provider() {
        let cfg: Config = serde_json::from_str(
            r#"{"active_model":"test-model","api_url":"","thinking":"enabled","reasoning_effort":"high"}"#,
        )
        .unwrap();
        assert_eq!(cfg.provider, "openai");
        assert_eq!(cfg.thinking, ThinkingMode::Enabled);
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::High);
    }

    #[test]
    fn test_defaults_for_missing_optional_fields() {
        let cfg: Config =
            serde_json::from_str(r#"{"active_model":"test-model","api_url":""}"#).unwrap();
        assert_eq!(cfg.provider, "openai");
        assert_eq!(cfg.thinking, ThinkingMode::Disabled);
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::Low);
        assert_eq!(cfg.ollama_context, DEFAULT_OLLAMA_CONTEXT);
    }

    #[test]
    fn test_parses_deepseek_options() {
        assert_eq!(
            "enabled".parse::<ThinkingMode>().unwrap(),
            ThinkingMode::Enabled
        );
        assert_eq!(
            "MAX".parse::<ReasoningEffort>().unwrap(),
            ReasoningEffort::Max
        );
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
            provider: "ollama".to_string(),
            active_model: "test-model".to_string(),
            api_url: "http://127.0.0.1:11434/v1".to_string(),
            thinking: ThinkingMode::Disabled,
            reasoning_effort: ReasoningEffort::Low,
            ollama_context: 8192,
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
