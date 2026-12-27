use crate::system::locale::get_target_locale;

include!(concat!(env!("OUT_DIR"), "/translations.rs"));

// Return the locale used for a message catalog, if one is available.
fn match_locale(locale: &str) -> Option<&'static str> {
    let base = locale
        .split(['.', '@'])
        .next()
        .unwrap_or(locale)
        .replace('-', "_");
    if let Some(exact) = AVAILABLE_LOCALES.iter().copied().find(|&item| item == base) {
        return Some(exact);
    }
    let language = base.split('_').next().unwrap_or(base.as_str());
    AVAILABLE_LOCALES
        .iter()
        .copied()
        .find(|&item| item.split('_').next() == Some(language))
}

// Translate a message for an explicit locale.
pub fn tr_in(locale: &str, msgid: &str) -> String {
    match_locale(locale)
        .and_then(|locale| lookup(locale, msgid))
        .unwrap_or(msgid)
        .to_string()
}

// Translate a message for the current process locale.
pub fn tr(msgid: &str) -> String {
    tr_in(&get_target_locale(), msgid)
}

fn fill_message(template: &str, args: &[String]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    let mut next_arg = 0usize;

    while let Some(open) = rest.find('{') {
        let Some(close_offset) = rest[open..].find('}') else {
            break;
        };
        let close = open + close_offset;
        let spec = &rest[open + 1..close];
        let arg_index = if spec.is_empty() {
            let index = next_arg;
            next_arg += 1;
            Some(index)
        } else if spec.chars().all(|ch| ch.is_ascii_digit()) {
            spec.parse::<usize>().ok()
        } else {
            None
        };
        let Some(arg_index) = arg_index else {
            output.push_str(&rest[..=close]);
            rest = &rest[close + 1..];
            continue;
        };
        let Some(arg) = args.get(arg_index) else {
            output.push_str(&rest[..=close]);
            rest = &rest[close + 1..];
            continue;
        };
        output.push_str(&rest[..open]);
        output.push_str(arg);
        rest = &rest[close + 1..];
    }

    output.push_str(rest);
    output
}

// Translate a message with `{}` or `{N}` placeholders for an explicit locale.
pub fn tr_args_in(locale: &str, msgid: &str, args: &[String]) -> String {
    fill_message(&tr_in(locale, msgid), args)
}

// Translate a message with `{}` or `{N}` placeholders for the current locale.
pub fn tr_args(msgid: &str, args: &[String]) -> String {
    tr_args_in(&get_target_locale(), msgid, args)
}

// Return the compiled locale catalogs.
pub fn available_locales() -> &'static [&'static str] {
    AVAILABLE_LOCALES
}
