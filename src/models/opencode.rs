use std::process::Command;

use serde_json::Value;

use super::{ModelInfo, ModelProvider, Transport};
use crate::config::Config;
use crate::translation::prompt;

pub struct OpenCode;

pub static PROVIDER: OpenCode = OpenCode;

impl ModelProvider for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn name(&self) -> &'static str {
        "OpenCode"
    }

    fn default_api_url(&self) -> &'static str {
        ""
    }

    fn resolve_api_key(&self, _configured_key: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn transport(&self) -> Transport {
        Transport::OpenCodeCli
    }

    fn fetch_models(&self, _api_key: &str, _api_url: &str) -> Result<Vec<ModelInfo>, String> {
        list_models()
    }

    fn credential_hint(&self, _configured_key: &str) -> Option<&'static str> {
        Command::new("opencode")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
            .then_some("<OpenCode CLI>")
    }
}

pub fn translate(config: &Config, locale: &str, content: &str) -> Result<String, String> {
    let model = model_selector(&config.active_model);
    let prompt = format!(
        "Do not call tools or inspect files. Translate directly and return only the translated man page.\n\n{}\n\nHere is the original English man page content:\n\n{}",
        prompt::build_system_prompt(locale),
        content
    );

    let output = Command::new("opencode")
        .args([
            "run",
            "--format",
            "json",
            "--archived",
            "--title",
            "woman translation",
            "--agent",
            "plan",
            "--model",
            &model,
        ])
        .arg(&prompt)
        .output()
        .map_err(|error| format!("Failed to run OpenCode CLI: {}", error))?;

    let session_id = extract_session_id(&output.stdout);
    let result = parse_run_output(&output.stdout, output.status.success(), &output.stderr);

    if let Some(session_id) = session_id {
        cleanup_session(&session_id);
    }

    result
}

fn list_models() -> Result<Vec<ModelInfo>, String> {
    let output = Command::new("opencode")
        .arg("models")
        .output()
        .map_err(|error| format!("Failed to run OpenCode CLI: {}", error))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("OpenCode CLI failed: {}", stderr.trim()));
    }

    Ok(parse_models_output(&output.stdout))
}

fn parse_models_output(stdout: &[u8]) -> Vec<ModelInfo> {
    let text = String::from_utf8_lossy(stdout);
    let mut models = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        let Some(id) = line.strip_prefix("opencode/") else {
            continue;
        };
        if id.is_empty() {
            continue;
        }
        models.push(ModelInfo {
            id: id.to_string(),
            object: "model".to_string(),
            owned_by: "opencode".to_string(),
        });
    }

    models
}

fn model_selector(model: &str) -> String {
    if model.starts_with("opencode/") {
        model.to_string()
    } else {
        format!("opencode/{model}")
    }
}

fn extract_session_id(stdout: &[u8]) -> Option<String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|event| {
            event
                .get("sessionID")
                .and_then(Value::as_str)
                .filter(|session_id| !session_id.is_empty())
                .map(str::to_string)
        })
}

fn parse_run_output(stdout: &[u8], success: bool, stderr: &[u8]) -> Result<String, String> {
    let text = String::from_utf8_lossy(stdout);
    let mut current_part_id: Option<String> = None;
    let mut current_text = String::new();
    let mut final_text = String::new();

    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };

        match event.get("type").and_then(Value::as_str) {
            Some("step_start") => {
                current_part_id = None;
                current_text.clear();
            }
            Some("text") => {
                let Some(part) = event.get("part") else {
                    continue;
                };
                let part_id = part.get("id").and_then(Value::as_str).map(str::to_string);
                let part_text = part.get("text").and_then(Value::as_str).unwrap_or("");

                if part_id.is_some() && part_id == current_part_id {
                    current_text = part_text.to_string();
                } else {
                    current_text.push_str(part_text);
                    current_part_id = part_id;
                }
            }
            Some("step_finish") => {
                if !current_text.trim().is_empty() {
                    final_text = current_text.trim().to_string();
                }
                current_part_id = None;
                current_text.clear();
            }
            _ => {}
        }
    }

    if final_text.is_empty() && !current_text.trim().is_empty() {
        final_text = current_text.trim().to_string();
    }

    if !success {
        let stderr = String::from_utf8_lossy(stderr);
        let stderr = stderr.trim();
        return Err(if stderr.is_empty() {
            "OpenCode CLI failed without an error message".to_string()
        } else {
            format!("OpenCode CLI failed: {}", stderr)
        });
    }

    if final_text.is_empty() {
        Err("OpenCode CLI returned no text".to_string())
    } else {
        Ok(final_text)
    }
}

fn cleanup_session(session_id: &str) {
    match Command::new("opencode")
        .args(["session", "delete", session_id])
        .output()
    {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "[woman] warning: failed to delete temporary OpenCode session {}: {}",
                session_id,
                stderr.trim()
            );
        }
        Err(error) => {
            eprintln!(
                "[woman] warning: failed to delete temporary OpenCode session {}: {}",
                session_id, error
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_models_for_opencode_provider_only() {
        let output = b"opencode-go/deepseek-v4.1-flash\nopencode/deepseek-v4.1-flash-free\nopencode/mimo-v2.6-flash-free\n";
        let ids: Vec<_> = parse_models_output(output)
            .into_iter()
            .map(|model| model.id)
            .collect();
        assert_eq!(ids, ["deepseek-v4.1-flash-free", "mimo-v2.6-flash-free"]);
    }

    #[test]
    fn builds_model_selector() {
        assert_eq!(model_selector("test-model"), "opencode/test-model");
        assert_eq!(model_selector("opencode/test-model"), "opencode/test-model");
    }

    #[test]
    fn parses_run_events_and_uses_last_step() {
        let stdout = br#"{"type":"step_start","sessionID":"ses_test","part":{}}
{"type":"text","sessionID":"ses_test","part":{"id":"part_1","text":"intermediate"}}
{"type":"step_finish","sessionID":"ses_test","part":{"reason":"tool-calls"}}
{"type":"step_start","sessionID":"ses_test","part":{}}
{"type":"text","sessionID":"ses_test","part":{"id":"part_2","text":"final "}}
{"type":"text","sessionID":"ses_test","part":{"id":"part_2","text":"final text"}}
{"type":"step_finish","sessionID":"ses_test","part":{"reason":"stop"}}
"#;

        assert_eq!(extract_session_id(stdout).as_deref(), Some("ses_test"));
        assert_eq!(parse_run_output(stdout, true, b"").unwrap(), "final text");
    }

    #[test]
    fn reports_cli_failure() {
        let error = parse_run_output(b"", false, b"authentication required").unwrap_err();
        assert!(error.contains("authentication required"));
    }
}
