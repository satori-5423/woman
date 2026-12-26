use woman::config::{Config, DEFAULT_OLLAMA_CONTEXT, ReasoningEffort, ThinkingMode};

#[test]
fn roundtrips_config() {
    let cfg = Config {
        provider: "deepseek".to_string(),
        active_model: "test-model".to_string(),
        api_url: "https://example.invalid/v1".to_string(),
        thinking: ThinkingMode::Enabled,
        reasoning_effort: ReasoningEffort::High,
        ..Config::default()
    };
    let json = serde_json::to_string(&cfg).unwrap();
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, cfg);
}

#[test]
fn loads_existing_config_without_provider() {
    let cfg: Config = serde_json::from_str(
        r#"{"active_model":"test-model","api_url":"","thinking":"enabled","reasoning_effort":"high"}"#,
    )
    .unwrap();
    assert_eq!(cfg.provider, "openai");
    assert_eq!(cfg.thinking, ThinkingMode::Enabled);
    assert_eq!(cfg.reasoning_effort, ReasoningEffort::High);
}

#[test]
fn defaults_missing_optional_fields() {
    let cfg: Config =
        serde_json::from_str(r#"{"active_model":"test-model","api_url":""}"#).unwrap();
    assert_eq!(cfg.provider, "openai");
    assert_eq!(cfg.thinking, ThinkingMode::Disabled);
    assert_eq!(cfg.reasoning_effort, ReasoningEffort::Low);
    assert_eq!(cfg.ollama_context, DEFAULT_OLLAMA_CONTEXT);
}

#[test]
fn parses_option_values() {
    assert_eq!(
        "enabled".parse::<ThinkingMode>().unwrap(),
        ThinkingMode::Enabled
    );
    assert_eq!(
        "MAX".parse::<ReasoningEffort>().unwrap(),
        ReasoningEffort::Max
    );
}
