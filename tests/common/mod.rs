use std::path::PathBuf;

pub fn temp_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("woman-test-{}-{}", std::process::id(), name))
}
