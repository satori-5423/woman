use flate2::read::MultiGzDecoder;
use std::io::Read;
use std::path::Path;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Read man page source, decompressing gzip input or treating it as plain text.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Failed to read file {}: {}", path.display(), e))?;
    decode(&bytes).map_err(|e| format!("Failed to read man page {}: {}", path.display(), e))
}

fn decode(bytes: &[u8]) -> Result<String, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    #[test]
    fn decodes_plain_text() {
        assert_eq!(
            decode(b".TH TEST 1\nplain\n").unwrap(),
            ".TH TEST 1\nplain\n"
        );
    }

    #[test]
    fn decodes_gzip_content() {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(b".TH TEST 1\ngzip\n").unwrap();
        let bytes = encoder.finish().unwrap();

        assert_eq!(decode(&bytes).unwrap(), ".TH TEST 1\ngzip\n");
    }

    #[test]
    fn rejects_corrupt_gzip_content() {
        let error = decode(&[0x1f, 0x8b, 0x08, 0x00, 0xff]).unwrap_err();
        assert!(error.contains("invalid gzip data"));
    }
}
