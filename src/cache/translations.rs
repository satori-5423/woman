use std::path::{Path, PathBuf};

use crate::i18n::{tr, tr_args};
use crate::system::{files, paths};

// Return the cache path for an original man page under the given locale.
pub fn path_for(original_path: &Path, locale: &str) -> Result<PathBuf, String> {
    if locale.is_empty() || matches!(locale, "." | "..") || locale.contains(['/', '\\', '\0']) {
        return Err(tr("Invalid locale for translation cache path."));
    }

    let translations_dir = paths::data_dir()?.join("translations").join(locale);
    Ok(cache_path(&translations_dir, original_path))
}

pub fn cache_path(translations_dir: &Path, original_path: &Path) -> PathBuf {
    let mut components = original_path.components();
    if original_path.is_absolute() {
        components.next();
    }

    let mut path = translations_dir.join(components.as_path());
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
    {
        path.set_extension("");
    }
    path
}

// Read a cached translation as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| {
        tr_args(
            "Failed to read cached translation {}: {}",
            &[path.display().to_string(), e.to_string()],
        )
    })
}

// Write a cached translation as plain text, creating parent directories.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    files::write_atomic(path, content.as_bytes(), false)
}
