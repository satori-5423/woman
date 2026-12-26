use std::env;

use woman::system::locale;

#[test]
fn recognizes_english_and_fallback_locales() {
    let cases = [
        ("en_US.UTF-8", true),
        ("en_GB.UTF-8", true),
        ("en_AU", true),
        ("en", true),
        ("EN_us", true),
        ("C", true),
        ("C.UTF-8", true),
        ("C@euro", true),
        ("POSIX", true),
        ("POSIX.UTF-8", true),
        ("c", true),
        ("posix", true),
        ("zh_CN.UTF-8", false),
        ("ja_JP.UTF-8", false),
        ("fr_FR.UTF-8", false),
        ("de_DE", false),
        ("eng", false),
        ("", false),
    ];

    for (locale, expected) in cases {
        assert_eq!(
            locale::is_english_locale(locale),
            expected,
            "locale: {locale:?}"
        );
    }
}

#[test]
fn selects_locale_from_environment() {
    const VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];
    let saved: Vec<_> = VARIABLES
        .iter()
        .map(|name| (*name, env::var(name).ok()))
        .collect();

    unsafe {
        for name in VARIABLES {
            env::remove_var(name);
        }
    }

    let fallback = locale::get_target_locale();

    unsafe {
        env::set_var("LC_ALL", "");
        env::set_var("LANG", "zh_CN.UTF-8");
    }
    let skip_empty = locale::get_target_locale();

    unsafe {
        env::set_var("LC_ALL", "ja_JP.UTF-8");
        env::set_var("LC_MESSAGES", "fr_FR.UTF-8");
    }
    let precedence = locale::get_target_locale();

    for (name, value) in saved {
        unsafe {
            match value {
                Some(value) => env::set_var(name, value),
                None => env::remove_var(name),
            }
        }
    }

    assert_eq!(fallback, "C");
    assert_eq!(skip_empty, "zh_CN.UTF-8");
    assert_eq!(precedence, "ja_JP.UTF-8");
}
