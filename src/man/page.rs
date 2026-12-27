use flate2::read::MultiGzDecoder;
use std::io::Read;
use std::path::Path;

use crate::i18n::tr_args;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

// Read man page source, decompressing gzip input or treating it as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| {
        tr_args(
            "Failed to read file {}: {}",
            &[path.display().to_string(), e.to_string()],
        )
    })?;
    decode(&bytes).map_err(|e| {
        tr_args(
            "Failed to read man page {}: {}",
            &[path.display().to_string(), e],
        )
    })
}

pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(&GZIP_MAGIC) {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }

    let mut decoder = MultiGzDecoder::new(bytes);
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|e| tr_args("invalid gzip data: {}", &[e.to_string()]))?;
    Ok(String::from_utf8_lossy(&decoded).into_owned())
}
