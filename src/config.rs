use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Provider {
    #[default]
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "deepseek")]
    DeepSeek,
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "opencode-go")]
    OpenCodeGo,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::DeepSeek => "deepseek",
            Self::Ollama => "ollama",
            Self::OpenCodeGo => "opencode-go",
        }
    }
}

impl FromStr for Provider {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "openai" | "openai-compatible" => Ok(Self::OpenAi),
            "deepseek" => Ok(Self::DeepSeek),
            "ollama" => Ok(Self::Ollama),
            "opencode-go" => Ok(Self::OpenCodeGo),
            _ => Err("provider must be one of: openai, deepseek, ollama, opencode-go".to_string()),
        }
    }
}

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

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    #[serde(default)]
    pub provider: Provider,
    pub active_model: String,
    pub api_key: String,
    pub api_url: String,
    /// DeepSeek-specific thinking mode.
    #[serde(default)]
    pub thinking: ThinkingMode,
    /// DeepSeek-specific reasoning effort, used only when thinking is enabled.
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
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
            provider: Provider::DeepSeek,
            active_model: "test-model".to_string(),
            api_key: "k".to_string(),
            api_url: "https://example.invalid/v1".to_string(),
            thinking: ThinkingMode::Enabled,
            reasoning_effort: ReasoningEffort::High,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn test_loads_existing_config_without_provider() {
        let cfg: Config = serde_json::from_str(
            r#"{"active_model":"test-model","api_key":"k","api_url":"","thinking":"enabled","reasoning_effort":"high"}"#,
        )
        .unwrap();
        assert_eq!(cfg.provider, Provider::OpenAi);
        assert_eq!(cfg.thinking, ThinkingMode::Enabled);
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::High);
    }

    #[test]
    fn test_defaults_for_missing_optional_fields() {
        let cfg: Config =
            serde_json::from_str(r#"{"active_model":"test-model","api_key":"k","api_url":""}"#)
                .unwrap();
        assert_eq!(cfg.provider, Provider::OpenAi);
        assert_eq!(cfg.thinking, ThinkingMode::Disabled);
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::Low);
    }

    #[test]
    fn test_parses_provider_and_deepseek_options() {
        assert_eq!(
            "opencode-go".parse::<Provider>().unwrap(),
            Provider::OpenCodeGo
        );
        assert_eq!(
            "openai-compatible".parse::<Provider>().unwrap(),
            Provider::OpenAi
        );
        assert!("unknown".parse::<Provider>().is_err());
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
            provider: Provider::Ollama,
            active_model: "test-model".to_string(),
            api_key: String::new(),
            api_url: "http://127.0.0.1:11434/v1".to_string(),
            thinking: ThinkingMode::Disabled,
            reasoning_effort: ReasoningEffort::Low,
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
