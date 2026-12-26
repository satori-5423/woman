use std::env;

use woman::locale;

fn bypasses(args: &[&str]) -> bool {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    locale::should_bypass_translation(&args)
}

#[test]
fn recognizes_english_and_fallback_locales() {
    let cases = [
        ("en_US.UTF-8", true),
        ("en_GB.UTF-8", true),
        ("en_AU", true),
        ("C", true),
        ("POSIX", true),
        ("c", true),
        ("posix", true),
        ("EN_us", true),
        ("zh_CN.UTF-8", false),
        ("ja_JP.UTF-8", false),
        ("fr_FR.UTF-8", false),
        ("de_DE", false),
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
fn falls_back_to_c_when_locale_variables_are_unset() {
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

    let result = locale::get_target_locale();

    for (name, value) in saved {
        unsafe {
            match value {
                Some(value) => env::set_var(name, value),
                None => env::remove_var(name),
            }
        }
    }

    assert_eq!(result, "C");
}

#[test]
fn bypasses_non_translation_options() {
    let cases: &[(&[&str], bool)] = &[
        (&["-h"], true),
        (&["--help"], true),
        (&["-V"], true),
        (&["--version"], true),
        (&["-k"], true),
        (&["--apropos"], true),
        (&["-f"], true),
        (&["--whatis"], true),
        (&["-K"], true),
        (&["--global-apropos"], true),
        (&["-l"], true),
        (&["--local-file"], true),
        (&["ls"], false),
        (&["1", "ls"], false),
        (&["-w", "ls"], false),
        (&[], false),
        (&["-k", "ls"], true),
        (&["ls", "--help"], true),
        (&["-kh"], true),
        (&["-lk", "ls"], true),
        (&["-aw", "ls"], false),
        (&["-P", "cat", "ls"], false),
        (&["-t"], false),
    ];

    for (args, expected) in cases {
        assert_eq!(bypasses(args), *expected, "args: {args:?}");
    }
}
