use crate::system::{files, paths};

/// Write the model IDs fetched by `woman model list` for shell completion.
pub fn write_model_list(model_ids: &[&str]) -> Result<(), String> {
    let path = paths::cache_dir()?.join("models.txt");
    let mut content = model_ids.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    files::write_atomic(&path, content.as_bytes(), false)
}
