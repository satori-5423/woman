use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::i18n::tr_args;

// Write a file atomically via a temporary file in the same directory.
//
// When `private` is true, the file is created with owner-only permissions.
pub fn write_atomic(path: &Path, content: &[u8], private: bool) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| tr_args("Path has no parent: {}", &[path.display().to_string()]))?;
    fs::create_dir_all(parent).map_err(|error| {
        tr_args(
            "Failed to create directory {}: {}",
            &[parent.display().to_string(), error.to_string()],
        )
    })?;

    let temp_path = temporary_path(path);
    let write_result = if private {
        write_private(&temp_path, content)
    } else {
        fs::write(&temp_path, content).map_err(|error| {
            tr_args(
                "Failed to write {}: {}",
                &[temp_path.display().to_string(), error.to_string()],
            )
        })
    };

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(tr_args(
            "Failed to move file into place at {}: {}",
            &[path.display().to_string(), error.to_string()],
        ));
    }

    Ok(())
}

fn write_private(path: &Path, content: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(path).map_err(|error| {
        tr_args(
            "Failed to create {}: {}",
            &[path.display().to_string(), error.to_string()],
        )
    })?;
    file.write_all(content)
        .and_then(|()| file.sync_all())
        .map_err(|error| {
            tr_args(
                "Failed to write {}: {}",
                &[path.display().to_string(), error.to_string()],
            )
        })
}

fn temporary_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .map(OsString::from)
        .unwrap_or_else(|| OsString::from("woman"));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();

    let mut temp_name = OsString::from(".");
    temp_name.push(file_name);
    temp_name.push(format!(".{}.{}.tmp", std::process::id(), nanos));
    path.with_file_name(temp_name)
}
