use std::process::Command;

use serde_json::Value;

use super::ModelInfo;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::{tr, tr_args};
pub(super) fn is_available() -> bool {
    Command::new("opencode")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

pub(super) fn access_token() -> Option<String> {
    let output = Command::new("opencode")
        .args(["auth", "export"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_credentials(&output.stdout, unix_time_millis())
}

pub fn parse_credentials(bytes: &[u8], now_millis: u64) -> Option<String> {
    let credentials: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let entry = credentials.as_array()?.iter().find(|entry| {
        entry.get("integrationID").and_then(|value| value.as_str()) == Some("opencode")
            && entry.get("active").and_then(|value| value.as_bool()) == Some(true)
    })?;
    let value = entry.get("value")?;
    if value
        .get("expires")
        .and_then(|expires| expires.as_u64())
        .is_some_and(|expires| expires <= now_millis)
    {
        return None;
    }
    value
        .get("access")
        .and_then(|access| access.as_str())
        .filter(|access| !access.is_empty())
        .map(str::to_string)
}

fn unix_time_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

pub fn parse_models_output(stdout: &[u8]) -> Vec<ModelInfo> {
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

pub fn model_selector(model: &str) -> String {
    if model.starts_with("opencode/") {
        model.to_string()
    } else {
        format!("opencode/{model}")
    }
}

pub fn extract_session_id(stdout: &[u8]) -> Option<String> {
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

pub fn parse_run_output(stdout: &[u8], success: bool, stderr: &[u8]) -> Result<String, String> {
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
            tr("OpenCode CLI failed without an error message")
        } else {
            tr_args("OpenCode CLI failed: {}", &[stderr.to_string()])
        });
    }

    if final_text.is_empty() {
        Err(tr("OpenCode CLI returned no text"))
    } else {
        Ok(final_text)
    }
}
