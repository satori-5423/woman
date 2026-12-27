use super::debug::dump_response_body;
use super::parse::is_sse_done_line;
use crate::i18n::tr_args;

// Read the body incrementally and stop after the terminal SSE line instead of
// waiting for the server to close the connection. The size cap limits runaway
// model output relative to the source page.
pub(super) fn read_response_body(
    mut response: reqwest::blocking::Response,
    source_len: usize,
    debug: bool,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let max_bytes = std::cmp::max(source_len * 50, 1_000_000);
    let mut body = Vec::new();
    let mut buf = [0u8; 8192];
    let mut line_start = 0;

    loop {
        let count = response
            .read(&mut buf)
            .map_err(|e| tr_args("Failed to read response body: {}", &[e.to_string()]))?;
        if count == 0 {
            break;
        }

        let old_len = body.len();
        body.extend_from_slice(&buf[..count]);

        if body.len() > max_bytes {
            if debug {
                dump_response_body(&body, "last_response_overrun.txt");
            }
            return Err(tr_args(
                "API response exceeded the {} byte safety cap (source was {} bytes); the model appears to be generating an abnormally large amount of output. Try a different model with `woman model set-model <name>`, or inspect the raw response with WOMAN_DEBUG=1.",
                &[max_bytes.to_string(), source_len.to_string()],
            ));
        }

        let mut cursor = old_len;
        while let Some(offset) = body[cursor..].iter().position(|&byte| byte == b'\n') {
            let line_end = cursor + offset + 1;
            if is_sse_done_line(&body[line_start..line_end]) {
                return Ok(body);
            }
            line_start = line_end;
            cursor = line_end;
        }
    }

    Ok(body)
}
