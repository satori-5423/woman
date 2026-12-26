// Return the target locale from `LC_ALL`, `LC_MESSAGES`, or `LANG`.
pub fn get_target_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "C".to_string())
}

fn language(locale: &str) -> &str {
    let normalized = locale.split(['.', '@']).next().unwrap_or(locale);
    normalized.split(['_', '-']).next().unwrap_or(normalized)
}

// Match `C`, `POSIX`, and English locales.
pub fn is_english_locale(locale: &str) -> bool {
    let language = language(locale);
    language.eq_ignore_ascii_case("c")
        || language.eq_ignore_ascii_case("posix")
        || language.eq_ignore_ascii_case("en")
}

// Match Chinese locales.
pub fn is_chinese_locale(locale: &str) -> bool {
    language(locale).eq_ignore_ascii_case("zh")
}
