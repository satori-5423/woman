use flate2::read::GzDecoder;
use std::io::Read;
use std::path::Path;

/// Read man page source, decompressing gzip input or treating it as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();

    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open file {}: {}", path.display(), e))?;
    let mut decoder = GzDecoder::new(file);
    match decoder.read_to_end(&mut bytes) {
        Ok(_) => return Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(_) => drop(decoder),
    }

    let mut file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open file {}: {}", path.display(), e))?;
    bytes.clear();
    file.read_to_end(&mut bytes)
        .map_err(|e| format!("Failed to read file {}: {}", path.display(), e))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
