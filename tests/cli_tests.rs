use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

use common::temp_dir;
use woman::config::{Config, ReasoningEffort, ThinkingMode};

fn prepare_secret_tool(root: &Path) -> (PathBuf, PathBuf) {
    let secret_dir = root.join("secrets");
    fs::create_dir_all(&secret_dir).unwrap();
    let tool = root.join("secret-tool");
    fs::write(
        &tool,
        r#"#!/bin/sh
case "$1" in
  store)
    for last; do :; done
    cat > "$WOMAN_SECRET_TEST_DIR/$last"
    ;;
  lookup)
    for last; do :; done
    file="$WOMAN_SECRET_TEST_DIR/$last"
    if [ -f "$file" ]; then cat "$file"; else exit 1; fi
    ;;
  clear)
    for last; do :; done
    file="$WOMAN_SECRET_TEST_DIR/$last"
    if [ -f "$file" ]; then rm "$file"; else exit 1; fi
    ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&tool).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&tool, permissions).unwrap();
    (tool, secret_dir)
}

fn run(root: &Path, args: &[&str]) -> Output {
    let (secret_tool, secret_dir) = prepare_secret_tool(root);
    Command::new(env!("CARGO_BIN_EXE_woman"))
        .args(args)
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("WOMAN_SECRET_TOOL", secret_tool)
        .env("WOMAN_SECRET_TEST_DIR", secret_dir)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output()
        .unwrap()
}

fn run_with_stdin(root: &Path, args: &[&str], input: &str) -> Output {
    let (secret_tool, secret_dir) = prepare_secret_tool(root);
    let mut child = Command::new(env!("CARGO_BIN_EXE_woman"))
        .args(args)
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("WOMAN_SECRET_TOOL", secret_tool)
        .env("WOMAN_SECRET_TEST_DIR", secret_dir)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn run_with_locale(root: &Path, args: &[&str], locale: &str) -> Output {
    let (secret_tool, secret_dir) = prepare_secret_tool(root);
    Command::new(env!("CARGO_BIN_EXE_woman"))
        .args(args)
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("WOMAN_SECRET_TOOL", secret_tool)
        .env("WOMAN_SECRET_TEST_DIR", secret_dir)
        .env("LC_ALL", locale)
        .env("LANG", locale)
        .output()
        .unwrap()
}

#[test]
fn prints_localized_chinese_cli_messages() {
    let root = temp_dir("chinese-cli");
    let _ = fs::remove_dir_all(&root);

    let output = run_with_locale(&root, &["model", "set-model", "测试模型"], "zh_CN.UTF-8");
    assert!(output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("模型已更新为：测试模型"),
        "stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    let show = run_with_locale(&root, &["model", "show"], "zh_CN.UTF-8");
    assert!(show.status.success());
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("提供商：      openai"), "stdout: {stdout}");
    assert!(
        stdout.contains("当前模型：    测试模型"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("API 密钥：    <未设置>"),
        "stdout: {stdout}"
    );

    let output = run_with_locale(&root, &["model", "unknown"], "zh_CN.UTF-8");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("未知的模型子命令"), "stderr: {stderr}");
    assert!(stderr.contains("woman model help"), "stderr: {stderr}");

    let output = run_with_locale(&root, &["model", "set-model"], "zh_CN.UTF-8");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("请指定模型名称"), "stderr: {stderr}");
    assert!(
        stderr.contains("用法：woman model set-model"),
        "stderr: {stderr}"
    );

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn set_key_reads_from_stdin() {
    let root = temp_dir("stdin-key");
    let _ = fs::remove_dir_all(&root);

    let output = run_with_stdin(&root, &["model", "set-key"], "piped-secret\n");
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(root.join("secrets/openai")).unwrap(),
        "piped-secret"
    );

    fs::remove_dir_all(&root).unwrap();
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

    assert!(stdout.contains("API Key:      ••••••••"));
    assert_eq!(
        fs::read_to_string(root.join("secrets/deepseek")).unwrap(),
        "secret-key"
    );

    let config_path = root.join("config/woman/config.json");
    let saved: Config = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(saved.provider, "deepseek");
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
    let output = run(&root, &["model", "set-context", "32768"]);
    assert!(output.status.success());
    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Provider:     ollama"));
    assert!(stdout.contains("API URL:      http://127.0.0.1:11434/v1"));
    assert!(stdout.contains("Ollama Context: 32768"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn changing_provider_clears_connection_settings() {
    let root = temp_dir("switch");
    let _ = fs::remove_dir_all(&root);

    for args in [
        &["model", "set-model", "old-model"][..],
        &["model", "set-key", "old-key"],
        &["model", "set-url", "https://example.invalid/v1"],
    ] {
        assert!(run(&root, args).status.success());
    }

    let output = run(&root, &["model", "set-provider", "ollama"]);
    assert!(output.status.success());

    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Active Model: <not set>"));
    assert!(stdout.contains("API Key:      <not set>"));
    assert!(stdout.contains("API URL:      http://127.0.0.1:11434/v1"));
    assert!(!stdout.contains("(custom override)"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn masks_short_and_long_api_keys() {
    let root = temp_dir("mask-keys");
    let _ = fs::remove_dir_all(&root);

    assert!(
        run(&root, &["model", "set-key", "123456789"])
            .status
            .success()
    );
    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(
        stdout.contains("API Key:      ••••••••"),
        "stdout: {stdout}"
    );
    assert!(!stdout.contains("1234"), "stdout: {stdout}");

    assert!(
        run(&root, &["model", "set-key", "12345678901234567890"])
            .status
            .success()
    );
    let show = run(&root, &["model", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(
        stdout.contains("API Key:      1234••••••••7890"),
        "stdout: {stdout}"
    );

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn empty_key_removes_stored_key() {
    let root = temp_dir("clear-key");
    let _ = fs::remove_dir_all(&root);

    assert!(run(&root, &["model", "set-key", "secret"]).status.success());
    assert!(root.join("secrets/openai").exists());
    assert!(run(&root, &["model", "set-key", ""]).status.success());
    assert!(!root.join("secrets/openai").exists());

    let show = run(&root, &["model", "show"]);
    assert!(String::from_utf8_lossy(&show.stdout).contains("API Key:      <not set>"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn thinking_settings_require_supporting_provider() {
    let root = temp_dir("thinking-provider");
    let _ = fs::remove_dir_all(&root);

    let output = run(&root, &["model", "set-thinking", "enabled"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not supported by provider 'openai'"));
}

#[test]
fn validates_extra_arguments_and_unknown_subcommands() {
    let root = temp_dir("validation");
    let _ = fs::remove_dir_all(&root);

    assert!(run(&root, &["model", "set-model", ""]).status.success());
    let show = run(&root, &["model", "show"]);
    assert!(String::from_utf8_lossy(&show.stdout).contains("Active Model: <not set>"));

    assert!(run(&root, &["model", "set-url", ""]).status.success());
    let show = run(&root, &["model", "show"]);
    assert!(String::from_utf8_lossy(&show.stdout).contains("https://api.openai.com/v1"));

    let output = run(&root, &["model", "set-model", "first", "extra"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ignoring extra arguments: extra"));
    let show = run(&root, &["model", "show"]);
    assert!(String::from_utf8_lossy(&show.stdout).contains("Active Model: first"));

    let output = run(&root, &["model", "show", "extra"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ignoring extra arguments: extra"));

    let output = run(&root, &["model", "unknown-subcommand"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown model subcommand"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn prints_woman_version() {
    let root = temp_dir("version");
    let _ = fs::remove_dir_all(&root);

    for flag in ["--version", "-V"] {
        let output = run(&root, &[flag]);
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            format!("woman {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

fn run_help(root: &Path, args: &[&str], locale: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_woman"))
        .args(args)
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("LC_ALL", locale)
        .env("LANG", locale)
        .env("MANPAGER", "cat")
        .env("PAGER", "cat")
        .env("MANWIDTH", "100")
        .output()
        .unwrap()
}

#[test]
fn fish_falls_back_to_fish_manpath_only_when_man_cannot_find_page() {
    if Command::new("fish").arg("--version").output().is_err()
        || !Path::new("/usr/share/fish/man").is_dir()
    {
        return;
    }
    let root = temp_dir("fish-manpath");
    let _ = fs::remove_dir_all(&root);
    let bin_dir = root.join("bin");
    let config_dir = root.join("config");
    let data_dir = root.join("data");
    let cache_dir = root.join("cache");
    fs::create_dir_all(&bin_dir).unwrap();
    fs::create_dir_all(&config_dir).unwrap();
    fs::create_dir_all(&cache_dir).unwrap();
    let system_cache = data_dir.join("woman/translations/zh_CN.UTF-8/usr/share/man/man1/test.1");
    let fish_cache = data_dir.join("woman/translations/zh_CN.UTF-8/usr/share/fish/man/man1/abbr.1");
    let fish_test_cache =
        data_dir.join("woman/translations/zh_CN.UTF-8/usr/share/fish/man/man1/test.1");
    fs::create_dir_all(system_cache.parent().unwrap()).unwrap();
    fs::create_dir_all(fish_cache.parent().unwrap()).unwrap();
    fs::write(&system_cache, ".TH TEST 1\n").unwrap();
    fs::write(&fish_cache, ".TH ABBR 1\n").unwrap();
    fs::write(&fish_test_cache, ".TH TEST 1\n").unwrap();

    let fake_man = bin_dir.join("man");
    fs::write(
        &fake_man,
        r#"#!/bin/sh
if [ "$1" != "-w" ]; then
  echo "DISPLAY:$*"
  exit 0
fi
page=
for arg do
  case "$arg" in -w) ;; *) page="$arg" ;; esac
done
case "$page" in
  test)
    case "$MANPATH" in
      *"/usr/share/fish/man"*) echo /usr/share/fish/man/man1/test.1 ;;
      *) echo /usr/share/man/man1/test.1 ;;
    esac
    ;;
  abbr)
    case "$MANPATH" in
      *"/usr/share/fish/man"*) echo /usr/share/fish/man/man1/abbr.1; exit 0 ;;
    esac
    exit 1
    ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&fake_man).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake_man, permissions).unwrap();

    let path = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let run_fish = |args: &str| {
        Command::new("fish")
            .args([
                "-c",
                &format!("command '{}' {args}", env!("CARGO_BIN_EXE_woman")),
            ])
            .env("PATH", &path)
            .env("XDG_CONFIG_HOME", &config_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("XDG_CACHE_HOME", &cache_dir)
            .env("LC_ALL", "zh_CN.UTF-8")
            .env("LANG", "zh_CN.UTF-8")
            .output()
            .unwrap()
    };

    let output = run_fish("-w test");
    assert!(
        output.status.success(),
        "status: {:?}, stdout: {:?}, stderr: {:?}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.trim_end().ends_with(system_cache.to_str().unwrap()),
        "stdout: {stdout}"
    );
    assert!(!stdout.contains("/usr/share/fish/man"), "stdout: {stdout}");

    let output = run_fish("-w abbr");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.trim_end().ends_with(fish_cache.to_str().unwrap()),
        "stdout: {stdout}"
    );

    let output = run_fish("'['");
    assert!(
        output.status.success(),
        "status: {:?}, stdout: {:?}, stderr: {:?}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(fish_test_cache.to_str().unwrap()),
        "alias did not resolve to fish test manpage: {stdout}"
    );
    assert!(!stdout.contains(system_cache.to_str().unwrap()));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn help_opens_localized_man_page() {
    for (locale, file_name) in [("zh_CN.UTF-8", "woman.zh_CN.1"), ("C", "woman.en.1")] {
        let root = temp_dir(&format!("help-{}", locale.replace('.', "-")));
        let _ = fs::remove_dir_all(&root);

        let output = run_help(&root, &["--help"], locale);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.stdout.is_empty());
        assert!(root.join("cache/woman/docs").join(file_name).exists());

        let output = run_help(&root, &["model", "set-model", "--help"], locale);
        assert!(output.status.success());

        fs::remove_dir_all(&root).unwrap();
    }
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

#[test]
fn creates_config_and_ignores_legacy_location() {
    let root = temp_dir("create-config");
    let _ = fs::remove_dir_all(&root);

    let legacy_path = root.join("data/woman/config.json");
    fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
    let legacy = Config {
        active_model: "legacy-model".to_string(),
        ..Config::default()
    };
    fs::write(&legacy_path, serde_json::to_string(&legacy).unwrap()).unwrap();

    let show = run(&root, &["model", "show"]);
    assert!(show.status.success());
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("Provider:     openai"));
    assert!(stdout.contains("Active Model: <not set>"));

    let config_path = root.join("config/woman/config.json");
    let created: Config = serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(created, Config::default());
    let mode = fs::metadata(&config_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn migrates_plaintext_api_key_to_keyring() {
    let root = temp_dir("migrate-key");
    let _ = fs::remove_dir_all(&root);

    let config_path = root.join("config/woman/config.json");
    fs::create_dir_all(config_path.parent().unwrap()).unwrap();
    fs::write(
        &config_path,
        r#"{
  "provider": "deepseek",
  "active_model": "deepseek-flash",
  "api_key": "legacy-secret",
  "api_url": ""
}"#,
    )
    .unwrap();

    let show = run(&root, &["model", "show"]);
    assert!(show.status.success());
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("API Key:      ••••••••"));
    assert_eq!(
        fs::read_to_string(root.join("secrets/deepseek")).unwrap(),
        "legacy-secret"
    );

    let rewritten = fs::read_to_string(&config_path).unwrap();
    assert!(!rewritten.contains("legacy-secret"));
    assert!(!rewritten.contains("\"api_key\""));

    fs::remove_dir_all(&root).unwrap();
}
