use woman::i18n::{available_locales, tr_args_in, tr_in};

#[test]
fn loads_simplified_chinese_catalog_and_fallbacks() {
    assert_eq!(tr_in("zh_CN.UTF-8", "API key cleared."), "API 密钥已清除。");
    assert_eq!(
        tr_in(
            "zh_CN",
            "Failed to parse API response: expected a JSON chat completion or SSE stream"
        ),
        "解析 API 响应失败：应为 JSON 对话补全或 SSE 流"
    );
    assert_eq!(
        tr_in("zh_TW.UTF-8", "(no models returned)"),
        "（未返回模型）"
    );
    assert_eq!(tr_in("zh", "Model cleared."), "模型已清除。");
    for locale in ["C", "POSIX", "en_US.UTF-8", "fr_FR.UTF-8"] {
        assert_eq!(tr_in(locale, "API key cleared."), "API key cleared.");
    }
    assert!(available_locales().contains(&"zh_CN"));
}

#[test]
fn interpolates_translated_and_english_messages() {
    assert_eq!(
        tr_args_in(
            "zh_CN.UTF-8",
            "unexpected placeholder [[{}]] in translation segment {}",
            &["7".to_string(), "1".to_string()],
        ),
        "意外的占位符 [[7]] 出现在翻译片段 1"
    );
    assert_eq!(
        tr_args_in(
            "zh_CN.UTF-8",
            "Failed to write {}: {}",
            &["path".to_string(), "denied".to_string()],
        ),
        "写入 path 失败：denied"
    );
    assert_eq!(
        tr_args_in(
            "C",
            "Failed to write {}: {}",
            &["path".to_string(), "denied".to_string()],
        ),
        "Failed to write path: denied"
    );
    assert_eq!(
        tr_args_in(
            "C",
            "{1} before {0}",
            &["first".to_string(), "second".to_string()],
        ),
        "second before first"
    );
}

#[test]
fn simplified_chinese_catalog_has_no_missing_translations() {
    let po = include_str!("../po/zh_CN.po");
    assert_eq!(
        po.matches("msgstr \"\"\n\n").count(),
        0,
        "catalog contains untranslated entries"
    );
    assert!(
        !po.lines().any(|line| line.starts_with("#, fuzzy")),
        "catalog contains fuzzy entries"
    );
}
