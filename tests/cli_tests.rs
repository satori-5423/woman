use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use woman::config::{Config, Provider, ReasoningEffort, ThinkingMode};

fn run(data_home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_woman"))
        .args(args)
        .env("XDG_DATA_HOME", data_home)
        .output()
        .unwrap()
}

fn temp_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("woman-cli-test-{}-{}", std::process::id(), name))
}

#[test]
fn model_commands_persist_settings() {
    let root = temp_dir("persist");
    let _ = fs::remove_dir_all(&root);

    for args in [
        &["model", "set-provider", "deepseek"][..],
        &["model", "set-model", "test-model"],
        &["model", "set-key", "secret-key"],
        &["model", "set-url", "https://example.invalid/v1"],
        &["model", "set-thinking", "enabled"],
        &["model", "set-effort", "high"],
    ] {
        let output = run(&root, args);
        assert!(
            output.status.success(),
            "args: {args:?}, stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Provider:     deepseek"));
    assert!(stdout.contains("Active Model: test-model"));
    assert!(stdout.contains("API URL:      https://example.invalid/v1"));
    assert!(stdout.contains("(custom override)"));
    assert!(stdout.contains("Thinking:     enabled"));
    assert!(stdout.contains("Effort:       high"));

    let config_path = root.join("woman/config.json");
    let saved: Config = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(saved.provider, Provider::DeepSeek);
    assert_eq!(saved.active_model, "test-model");
    assert_eq!(saved.api_url, "https://example.invalid/v1");
    assert_eq!(saved.thinking, ThinkingMode::Enabled);
    assert_eq!(saved.reasoning_effort, ReasoningEffort::High);

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn show_uses_provider_default_urls() {
    let root = temp_dir("default-url");
    let _ = fs::remove_dir_all(&root);

    let output = run(&root, &["model", "set-model", "test-model"]);
    assert!(output.status.success());

    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Provider:     openai"));
    assert!(stdout.contains("API URL:      https://api.openai.com/v1"));

    let output = run(&root, &["model", "set-provider", "ollama"]);
    assert!(output.status.success());
    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Provider:     ollama"));
    assert!(stdout.contains("API URL:      http://127.0.0.1:11434/v1"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn thinking_settings_require_deepseek() {
    let root = temp_dir("thinking-provider");
    let _ = fs::remove_dir_all(&root);

    let output = run(&root, &["model", "set-thinking", "enabled"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("only supported by the DeepSeek provider")
    );
}

#[test]
fn model_commands_require_values() {
    let root = temp_dir("missing");
    let _ = fs::remove_dir_all(&root);

    let output = run(&root, &["model", "set-model"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Error: Please specify the model name")
    );
}
