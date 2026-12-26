use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use woman::config::Config;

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
        &["model", "set-model", "test-model"][..],
        &["model", "set-key", "secret-key"],
        &["model", "set-url", "https://example.invalid/v1"],
    ] {
        let output = run(&root, args);
        assert!(output.status.success(), "args: {args:?}");
    }

    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Active Model: test-model"));
    assert!(stdout.contains("API URL:      https://example.invalid/v1"));
    assert!(stdout.contains("(custom override)"));

    let config_path = root.join("woman/config.json");
    let saved: Config = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(saved.active_model, "test-model");
    assert_eq!(saved.api_url, "https://example.invalid/v1");

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn show_uses_openai_default_url() {
    let root = temp_dir("default-url");
    let _ = fs::remove_dir_all(&root);

    let output = run(&root, &["model", "set-model", "test-model"]);
    assert!(output.status.success());

    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("API URL:      https://api.openai.com/v1"));

    fs::remove_dir_all(&root).unwrap();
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
