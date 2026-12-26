use woman::models::api::{chat_completions_url, models_url};
use woman::models::ollama::native_chat_url;
use woman::models::opencode_cli::{
    extract_session_id, model_selector, parse_credentials, parse_models_output, parse_run_output,
};
use woman::models::{self, resolve_provider};

#[test]
fn resolves_provider_ids_aliases_and_default_urls() {
    let cases = [
        ("openai", "openai", "https://api.openai.com/v1"),
        ("openai-compatible", "openai", "https://api.openai.com/v1"),
        ("deepseek", "deepseek", "https://api.deepseek.com/v1"),
        ("ollama", "ollama", "http://127.0.0.1:11434/v1"),
        (
            "opencode-go",
            "opencode-go",
            "https://opencode.ai/inference/go/openai/v1",
        ),
        ("opencode", "opencode", ""),
    ];

    for (input, id, default_url) in cases {
        let provider = resolve_provider(input).unwrap();
        assert_eq!(provider.id(), id);
        assert_eq!(provider.default_api_url(), default_url);
        assert_eq!(models::resolve_api_url(provider, ""), default_url);
    }

    let ollama = resolve_provider("ollama").unwrap();
    assert_eq!(
        models::resolve_api_url(ollama, " http://gpu:11434/v1/ "),
        "http://gpu:11434/v1"
    );
    assert!(resolve_provider("unknown").is_err());
}

#[test]
fn builds_endpoint_urls() {
    assert_eq!(
        chat_completions_url("https://example.invalid/v1/"),
        "https://example.invalid/v1/chat/completions"
    );
    assert_eq!(
        models_url("https://example.invalid/v1/"),
        "https://example.invalid/v1/models"
    );
    assert_eq!(
        native_chat_url("http://127.0.0.1:11434/v1"),
        "http://127.0.0.1:11434/api/chat"
    );
    assert_eq!(
        native_chat_url("http://ollama.example:11434"),
        "http://ollama.example:11434/api/chat"
    );
}

#[test]
fn resolves_provider_api_keys() {
    let openai = resolve_provider("openai").unwrap();
    let deepseek = resolve_provider("deepseek").unwrap();
    let ollama = resolve_provider("ollama").unwrap();
    let opencode = resolve_provider("opencode").unwrap();

    assert_eq!(openai.resolve_api_key("configured").unwrap(), "configured");
    assert_eq!(ollama.resolve_api_key("").unwrap(), "");
    assert_eq!(opencode.resolve_api_key("").unwrap(), "");
    assert!(openai.resolve_api_key("").is_err());
    assert!(deepseek.resolve_api_key("").is_err());
}

#[test]
fn parses_opencode_cli_credentials() {
    let credentials = br#"[
        {"integrationID":"opencode","active":false,"value":{"access":"old","expires":9999999999999}},
        {"integrationID":"opencode","active":true,"value":{"access":"token","expires":9999999999999}}
    ]"#;
    assert_eq!(parse_credentials(credentials, 1).as_deref(), Some("token"));

    let expired =
        br#"[{"integrationID":"opencode","active":true,"value":{"access":"token","expires":1}}]"#;
    assert_eq!(parse_credentials(expired, 2), None);
}

#[test]
fn parses_opencode_models_for_provider_only() {
    let output = b"opencode-go/deepseek-v4.1-flash\nopencode/deepseek-v4.1-flash-free\nopencode/mimo-v2.6-flash-free\n";
    let ids: Vec<_> = parse_models_output(output)
        .into_iter()
        .map(|model| model.id)
        .collect();
    assert_eq!(ids, ["deepseek-v4.1-flash-free", "mimo-v2.6-flash-free"]);
}

#[test]
fn builds_opencode_model_selector() {
    assert_eq!(model_selector("test-model"), "opencode/test-model");
    assert_eq!(model_selector("opencode/test-model"), "opencode/test-model");
}

#[test]
fn parses_opencode_run_events_and_uses_last_step() {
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
fn reports_opencode_cli_failure() {
    let error = parse_run_output(b"", false, b"authentication required").unwrap_err();
    assert!(error.contains("authentication required"));
}
