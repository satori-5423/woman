use std::path::{Path, PathBuf};

use crate::system::{files, paths};

/// Return the cache path for an original man page under the given locale.
pub fn path_for(original_path: &Path, locale: &str) -> Result<PathBuf, String> {
    let translations_dir = paths::data_dir()?.join("translations").join(locale);
    Ok(cache_path(&translations_dir, original_path))
}

/// Write the model IDs fetched by `woman model list` for shell completion.
pub fn write_model_list(model_ids: &[&str]) -> Result<(), String> {
    let path = paths::cache_dir()?.join("models.txt");
    let mut content = model_ids.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    write(&path, &content)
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
    files::write_atomic(path, content.as_bytes(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_path_preserves_absolute_directory_and_drops_gzip_suffix() {
        let path = cache_path(
            Path::new("/cache/zh_CN"),
            Path::new("/usr/share/man/man1/ls.1.gz"),
        );
        assert_eq!(path, Path::new("/cache/zh_CN/usr/share/man/man1/ls.1"));
    }

    #[test]
    fn cache_path_keeps_plain_page_name() {
        let path = cache_path(Path::new("/cache/zh_CN"), Path::new("relative/path/tool.1"));
        assert_eq!(path, Path::new("/cache/zh_CN/relative/path/tool.1"));
    }

    #[test]
    fn writes_and_reads_cache_without_leaving_temporary_file() {
        let root = std::env::temp_dir().join(format!(
            "woman-cache-test-{}-{}",
            std::process::id(),
            "write"
        ));
        let path = root.join("nested/translation.1");
        let _ = std::fs::remove_dir_all(&root);

        write(&path, "content\n").unwrap();
        assert_eq!(read(&path).unwrap(), "content\n");
        let entries: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().collect();
        assert_eq!(entries.len(), 1);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
