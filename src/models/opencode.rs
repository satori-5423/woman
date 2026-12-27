use std::process::Command;

use super::opencode_cli::{
    extract_session_id, model_selector, parse_models_output, parse_run_output,
};
use super::{ModelInfo, ModelProvider, Transport};
use crate::config::Config;
use crate::i18n::{tr, tr_args};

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

    fn credential_hint(&self, _configured_key: &str) -> Option<String> {
        super::opencode_cli::is_available().then(|| crate::i18n::tr("<OpenCode CLI>"))
    }
}

pub fn chat(config: &Config, system_prompt: &str, user_content: &str) -> Result<String, String> {
    let model = model_selector(&config.active_model);
    let prompt = format!(
        "Do not call tools or inspect files. Return only the requested JSON response.\n\n{}\n\n{}",
        system_prompt, user_content
    );

    let title = tr("woman translation");
    let output = Command::new("opencode")
        .args([
            "run",
            "--format",
            "json",
            "--archived",
            "--title",
            &title,
            "--agent",
            "plan",
            "--model",
            &model,
        ])
        .arg(&prompt)
        .output()
        .map_err(|error| tr_args("Failed to run OpenCode CLI: {}", &[error.to_string()]))?;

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
        .map_err(|error| tr_args("Failed to run OpenCode CLI: {}", &[error.to_string()]))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(tr_args(
            "OpenCode CLI failed: {}",
            &[stderr.trim().to_string()],
        ));
    }

    Ok(parse_models_output(&output.stdout))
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
                "{}",
                tr_args(
                    "[woman] warning: failed to delete temporary OpenCode session {}: {}",
                    &[session_id.to_string(), stderr.trim().to_string()],
                )
            );
        }
        Err(error) => {
            eprintln!(
                "{}",
                tr_args(
                    "[woman] warning: failed to delete temporary OpenCode session {}: {}",
                    &[session_id.to_string(), error.to_string()],
                )
            );
        }
    }
}
