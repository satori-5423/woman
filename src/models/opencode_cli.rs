use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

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

fn parse_credentials(bytes: &[u8], now_millis: u64) -> Option<String> {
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
        assert_eq!(parse_credentials(credentials, 1).as_deref(), Some("token"));

        let expired = br#"[{"integrationID":"opencode","active":true,"value":{"access":"token","expires":1}}]"#;
        assert_eq!(parse_credentials(expired, 2), None);
    }
}
