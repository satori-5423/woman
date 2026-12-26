/// Return the target locale from `LC_ALL`, `LC_MESSAGES`, or `LANG`.
pub fn get_target_locale() -> String {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_else(|_| "C".to_string())
}

/// Match `C`, `POSIX`, and English locales.
pub fn is_english_locale(locale: &str) -> bool {
    let l = locale.to_lowercase();
    l == "c" || l == "posix" || l.starts_with("en")
}

/// Return true for man options that do not request a page for translation.
pub fn should_bypass_translation(args: &[String]) -> bool {
    const BYPASS_SHORT_FLAGS: &[char] = &['h', 'V', 'k', 'f', 'K', 'l'];

    for arg in args {
        if arg == "-h"
            || arg == "--help"
            || arg == "-V"
            || arg == "--version"
            || arg == "-k"
            || arg == "--apropos"
            || arg == "-f"
            || arg == "--whatis"
            || arg == "-K"
            || arg == "--global-apropos"
            || arg == "-l"
            || arg == "--local-file"
        {
            return true;
        }

        if arg.len() > 2
            && arg.starts_with('-')
            && !arg.starts_with("--")
            && arg[1..].chars().any(|c| BYPASS_SHORT_FLAGS.contains(&c))
        {
            return true;
        }
    }
    false
}
