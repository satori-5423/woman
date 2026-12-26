use flate2::read::MultiGzDecoder;
use std::io::Read;
use std::path::Path;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

// Read man page source, decompressing gzip input or treating it as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Failed to read file {}: {}", path.display(), e))?;
    decode(&bytes).map_err(|e| format!("Failed to read man page {}: {}", path.display(), e))
}

pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(&GZIP_MAGIC) {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }

    let mut decoder = MultiGzDecoder::new(bytes);
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|e| format!("invalid gzip data: {}", e))?;
    Ok(String::from_utf8_lossy(&decoded).into_owned())
}
