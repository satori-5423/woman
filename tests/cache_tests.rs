mod common;

use std::fs;
use std::path::Path;

use common::temp_dir;
use woman::cache::translations::{cache_path, path_for, read, write};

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
    let root = temp_dir("cache-write");
    let path = root.join("nested/translation.1");
    let _ = fs::remove_dir_all(&root);

    write(&path, "content\n").unwrap();
    assert_eq!(read(&path).unwrap(), "content\n");
    let entries: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().collect();
    assert_eq!(entries.len(), 1);

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn rejects_unsafe_locale_cache_components() {
    let original = Path::new("/usr/share/man/man1/wph.1.gz");
    for locale in [
        "",
        ".",
        "..",
        "../../escaped",
        "/tmp/escaped",
        "zh_CN/../../escaped",
        "zh_CN\\..\\escaped",
        "zh_CN\0escaped",
    ] {
        let error = path_for(original, locale).unwrap_err();
        assert!(
            error.contains(&woman::i18n::tr(
                "Invalid locale for translation cache path."
            )),
            "locale: {locale:?}, error: {error}"
        );
    }
}
