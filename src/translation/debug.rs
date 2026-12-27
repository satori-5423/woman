// Returns true when `WOMAN_DEBUG=1` is set, enabling timing diagnostics on stderr.
use crate::i18n::tr_args;
pub(super) fn debug_enabled() -> bool {
    std::env::var("WOMAN_DEBUG")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

// Save the raw API response body under the woman debug directory (best effort).
pub(super) fn dump_response_body(body: &[u8], filename: &str) {
    if let Ok(dir) = crate::system::paths::data_dir().map(|d| d.join("debug"))
        && std::fs::create_dir_all(&dir).is_ok()
    {
        let path = dir.join(filename);
        match std::fs::write(&path, body) {
            Ok(()) => eprintln!(
                "{}",
                tr_args(
                    "[woman] raw response saved to {}",
                    &[path.display().to_string()],
                )
            ),
            Err(e) => eprintln!(
                "{}",
                tr_args(
                    "[woman] warning: could not save debug response: {}",
                    &[e.to_string()],
                )
            ),
        }
    }
}
