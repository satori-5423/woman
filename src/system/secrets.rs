use std::io::Write;
use std::process::{Command, Stdio};

use crate::i18n::{tr, tr_args};

const SERVICE: &str = "woman";

fn secret_tool() -> String {
    std::env::var("WOMAN_SECRET_TOOL").unwrap_or_else(|_| "secret-tool".to_string())
}

fn label(provider: &str) -> String {
    tr_args("woman API key ({})", &[provider.to_string()])
}

fn lookup_args(provider: &str) -> [&str; 5] {
    ["lookup", "service", SERVICE, "provider", provider]
}

fn clear_args(provider: &str) -> [&str; 5] {
    ["clear", "service", SERVICE, "provider", provider]
}

// Store an API key in the system keyring.
pub fn set_api_key(provider: &str, api_key: &str) -> Result<(), String> {
    if api_key.is_empty() {
        return clear_api_key(provider);
    }

    let label = label(provider);
    let mut child = Command::new(secret_tool())
        .args([
            "store", "--label", &label, "service", SERVICE, "provider", provider,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            tr_args(
                "Failed to start secret-tool (install libsecret): {}",
                &[error.to_string()],
            )
        })?;

    {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| tr("Failed to open secret-tool stdin"))?;
        stdin.write_all(api_key.as_bytes()).map_err(|error| {
            tr_args(
                "Failed to send API key to secret-tool: {}",
                &[error.to_string()],
            )
        })?;
    }

    let output = child
        .wait_with_output()
        .map_err(|error| tr_args("Failed to run secret-tool: {}", &[error.to_string()]))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(tr_args(
            "Failed to store API key in system keyring: {}",
            &[String::from_utf8_lossy(&output.stderr).trim().to_string()],
        ))
    }
}

// Look up an API key in the system keyring.
pub fn get_api_key(provider: &str) -> Result<Option<String>, String> {
    let output = match Command::new(secret_tool())
        .args(lookup_args(provider))
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(tr_args(
                "Failed to run secret-tool (install libsecret): {}",
                &[error.to_string()],
            ));
        }
    };

    if output.status.success() {
        let key = String::from_utf8_lossy(&output.stdout)
            .trim_end_matches(['\r', '\n'])
            .to_string();
        return Ok((!key.is_empty()).then_some(key));
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.trim().is_empty() {
        Ok(None)
    } else {
        Err(tr_args(
            "Failed to read API key from system keyring: {}",
            &[stderr.trim().to_string()],
        ))
    }
}

// Remove an API key from the system keyring.
pub fn clear_api_key(provider: &str) -> Result<(), String> {
    let output = match Command::new(secret_tool())
        .args(clear_args(provider))
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(tr_args(
                "Failed to run secret-tool (install libsecret): {}",
                &[error.to_string()],
            ));
        }
    };

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.trim().is_empty() {
        Ok(())
    } else {
        Err(tr_args(
            "Failed to remove API key from system keyring: {}",
            &[stderr.trim().to_string()],
        ))
    }
}
