use std::env;

use woman::system::locale;

#[test]
fn recognizes_chinese_locales() {
    for locale in ["zh_CN.UTF-8", "zh_TW.UTF-8", "zh", "ZH_hk"] {
        assert!(locale::is_chinese_locale(locale), "locale: {locale}");
    }
    for locale in ["en_US.UTF-8", "C", "ja_JP.UTF-8", ""] {
        assert!(!locale::is_chinese_locale(locale), "locale: {locale}");
    }
}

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

mod paths {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use woman::system::paths::resolve_dir;

    #[test]
    fn uses_absolute_xdg_directory() {
        let path = resolve_dir(
            Some(OsString::from("/tmp/data")),
            Some(OsString::from("/home/user")),
            ".local/share",
        )
        .unwrap();
        assert_eq!(path, PathBuf::from("/tmp/data/woman"));
    }

    #[test]
    fn falls_back_to_home_directory() {
        let cache = resolve_dir(None, Some(OsString::from("/home/user")), ".cache").unwrap();
        assert_eq!(cache, PathBuf::from("/home/user/.cache/woman"));

        let config = resolve_dir(None, Some(OsString::from("/home/user")), ".config").unwrap();
        assert_eq!(config, PathBuf::from("/home/user/.config/woman"));
    }

    #[test]
    fn ignores_empty_and_relative_xdg_directories() {
        for value in [OsString::new(), OsString::from("relative/path")] {
            let path = resolve_dir(
                Some(value),
                Some(OsString::from("/home/user")),
                ".local/share",
            )
            .unwrap();
            assert_eq!(path, PathBuf::from("/home/user/.local/share/woman"));
        }
    }

    #[test]
    fn fails_without_xdg_or_home() {
        assert!(resolve_dir(None, None, ".cache").is_err());
    }
}
