use std::path::{Path, PathBuf};

use crate::config;

/// Return the cache path for an original man page under the given locale.
pub fn path_for(original_path: &Path, locale: &str) -> Result<PathBuf, String> {
    let translations_dir = config::get_woman_dir()?.join("translations").join(locale);
    Ok(cache_path(&translations_dir, original_path))
}

fn cache_path(translations_dir: &Path, original_path: &Path) -> PathBuf {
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

/// Read a cached translation as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Failed to read cached translation {}: {}",
            path.display(),
            e
        )
    })
}

/// Write a cached translation as plain text, creating parent directories.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create cache parent directory {}: {}",
                parent.display(),
                e
            )
        })?;
    }

    std::fs::write(path, content)
        .map_err(|e| format!("Failed to write cache file {}: {}", path.display(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_path_preserves_absolute_directory_and_drops_gzip_suffix() {
        let path = cache_path(
            Path::new("/cache/zh_CN"),
            Path::new("/usr/share/man/man1/ls.1.gz"),
        );
        assert_eq!(path, Path::new("/cache/zh_CN/usr/share/man/man1/ls.1"));
    }

    #[test]
    fn test_cache_path_keeps_plain_page_name() {
        let path = cache_path(Path::new("/cache/zh_CN"), Path::new("relative/path/tool.1"));
        assert_eq!(path, Path::new("/cache/zh_CN/relative/path/tool.1"));
    }
}
