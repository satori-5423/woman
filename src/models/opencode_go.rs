use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use super::ModelProvider;

pub struct OpenCodeGo;

pub static PROVIDER: OpenCodeGo = OpenCodeGo;

impl ModelProvider for OpenCodeGo {
    fn id(&self) -> &'static str {
        "opencode-go"
    }

    fn name(&self) -> &'static str {
        "OpenCode Go"
    }

    fn default_api_url(&self) -> &'static str {
        "https://opencode.ai/inference/go/openai/v1"
    }

    fn resolve_api_key(&self, configured_key: &str) -> Result<String, String> {
        let configured = configured_key.trim();
        if !configured.is_empty() {
            return Ok(configured.to_string());
        }

        opencode_cli_access_token().ok_or_else(|| {
            "Error: API key is not configured for OpenCode Go, and no active OpenCode CLI credential was found.\nSign in with OpenCode or set a key with: woman model set-key <api_key>"
                .to_string()
        })
    }

    fn credential_hint(&self, configured_key: &str) -> Option<&'static str> {
        if !configured_key.trim().is_empty() {
            return None;
        }
        opencode_cli_access_token()
            .is_some()
            .then_some("<OpenCode CLI>")
    }

    fn extra_headers(&self) -> Vec<(&'static str, String)> {
        vec![("x-opencode-session", session_id().to_string())]
    }
}

fn session_id() -> &'static str {
    static SESSION: OnceLock<String> = OnceLock::new();
    SESSION.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        format!("woman-{}-{}", std::process::id(), nanos)
    })
}

fn opencode_cli_access_token() -> Option<String> {
    let output = std::process::Command::new("opencode")
        .args(["auth", "export"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_opencode_export(&output.stdout, unix_time_millis())
}

fn parse_opencode_export(bytes: &[u8], now_millis: u64) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_opencode_cli_credentials() {
        let credentials = br#"[
            {"integrationID":"opencode","active":false,"value":{"access":"old","expires":9999999999999}},
            {"integrationID":"opencode","active":true,"value":{"access":"token","expires":9999999999999}}
        ]"#;
        assert_eq!(
            parse_opencode_export(credentials, 1).as_deref(),
            Some("token")
        );

        let expired = br#"[{"integrationID":"opencode","active":true,"value":{"access":"token","expires":1}}]"#;
        assert_eq!(parse_opencode_export(expired, 2), None);
    }
}
