use woman::translation::parse::{extract_translation, is_sse_done_line, parse_sse_stream};

#[test]
fn detects_sse_done_line() {
    assert!(is_sse_done_line(b"data: [DONE]\n"));
    assert!(is_sse_done_line(b"data:[DONE]\r\n"));
    assert!(is_sse_done_line(b"  data: [DONE]  "));
    assert!(!is_sse_done_line(b"data: [DONE"));
    assert!(!is_sse_done_line(b"xdata: [DONE]\n"));
    assert!(!is_sse_done_line(b""));
    assert!(!is_sse_done_line(b"data: [DONE]foo\n"));
}

#[test]
fn parses_compact_sse_data_prefix() {
    let body = "data:{\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n\
                data:{\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n\n\
                data: [DONE]\n\n";
    assert_eq!(parse_sse_stream(body).unwrap(), "你好世界");
}

#[test]
fn parses_crlf_and_multiline_sse_data() {
    let body = "data: {\"choices\":[{\"delta\":\r\n\
                data: {\"content\":\"你好\"}}]}\r\n\r\n\
                data: {\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\r\n\r\n\
                data: [DONE]\r\n\r\n";
    assert_eq!(parse_sse_stream(body).unwrap(), "你好世界");
}

#[test]
fn reports_sse_api_error() {
    let body = "data: {\"error\":{\"message\":\"bad request\"}}\n\n";
    let error = parse_sse_stream(body).unwrap_err();
    assert!(error.contains("bad request"));
}

#[test]
fn rejects_invalid_sse_json() {
    let body = "data: not-json\n\n";
    let error = parse_sse_stream(body).unwrap_err();
    assert!(error.contains("Failed to parse streaming response"));
}

#[test]
fn extracts_translation_from_json_response() {
    let body = r#"{"choices":[{"message":{"role":"assistant","content":"译文"}}]}"#;
    assert_eq!(extract_translation(body.as_bytes()).unwrap(), "译文");
}
