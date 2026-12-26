use serde_json::{Value, json};
use woman::translation::document::PreparedDocument;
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
fn rejects_non_json_non_sse_response() {
    for body in [&b"not json at all"[..], b"<html>bad gateway</html>", b""] {
        let error = extract_translation(body).unwrap_err();
        assert!(
            error.contains("Failed to parse API response"),
            "body: {:?}, error: {error}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn extracts_and_reassembles_roff_document() {
    let source = ".TH TEST 1\n\
.SH NAME\n\
test \\- sample\n\
.SH DESCRIPTION\n\
This is \\fBbold\\fR text\n\
across lines with \\- option.\n\
.TP\n\
.BR \\-a\n\
Include all.\n\n\
.nf\n\
code   block\n\
.fi\n\
.TS\n\
allbox;\n\
l l.\n\
A\tB\n\
.TE\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    assert_eq!(request["locale"], "zh_CN.UTF-8");
    let texts: Vec<_> = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        texts,
        [
            "NAME",
            "test [[0]] sample",
            "DESCRIPTION",
            "This is [[0]]bold[[1]] text across lines with [[2]] option.",
            "Include all."
        ]
    );

    let response = json!({
        "translations": [
            {"id": "0", "text": "名称"},
            {"id": 1, "text": "测试 [[0]] 示例"},
            {"id": "2", "text": "描述"},
            {"id": 3, "text": "这是 [[0]]粗体[[1]] 文本，跨行使用 [[2]] 选项。"},
            {"id": 4, "text": "包含全部。"}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(restored.contains(".SH 名称\n"));
    assert!(restored.contains("测试 \\- 示例\n"));
    assert!(restored.contains("这是 \\fB粗体\\fR 文本，跨行使用 \\- 选项。\n"));
    assert!(restored.contains(".BR \\-a\n包含全部。\n"));
    assert!(restored.contains(".nf\ncode   block\n.fi\n"));
    assert!(restored.contains("A\tB\n.TE\n"));
}

#[test]
fn leaves_plain_next_line_tags_untouched() {
    let source = ".SH OPTIONS\n.TP\n-a, --all\nInclude all entries.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let texts: Vec<_> = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["OPTIONS", "Include all entries."]);

    let restored = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"选项"},{"id":1,"text":"包含所有条目。"}]}"#,
        )
        .unwrap();
    assert!(restored.contains(".SH 选项\n.TP\n-a, --all\n包含所有条目。\n"));
}

#[test]
fn leaves_ambiguous_roff_content_untouched() {
    let link = "\\X'tty: link https://example.com'text\\X'tty: link'";
    let source = format!(
        ".SH NAME\n\
{link}\n\
continued \\c\n\
next line\n"
    );
    let document = PreparedDocument::prepare(&source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0]["text"], "NAME");

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"}]}"#)
        .unwrap();
    assert!(restored.contains(&format!(".SH 名称\n{link}\n")));
    assert!(restored.contains("continued \\c\nnext line\n"));
}

#[test]
fn rejects_missing_or_broken_placeholders() {
    let document = PreparedDocument::prepare(".SH NAME\n\\fBbold\\fR\n").unwrap();
    let error = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"粗体"}]}"#)
        .unwrap_err();
    assert!(error.contains("missing placeholder"));

    let error = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"[[7]]粗体[[0]]"}]}"#,
        )
        .unwrap_err();
    assert!(error.contains("unexpected placeholder"));

    let error = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"}]}"#)
        .unwrap_err();
    assert!(error.contains("expected 2"));
}

#[test]
fn restores_placeholders_after_literal_brackets() {
    let document =
        PreparedDocument::prepare(".SH SYNOPSIS\n\\fBbluetoothctl\\fP [\\-\\-options]\n").unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segment = &request["segments"][1];
    assert_eq!(
        segment["text"],
        "[[0]]bluetoothctl[[1]] [[[2]][[3]]options]"
    );

    let restored = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"简介"},{"id":1,"text":"[[0]]bluetoothctl[[1]] [[[2]][[3]]选项]"}]}"#,
        )
        .unwrap();
    assert!(restored.contains("\\fBbluetoothctl\\fP [\\-\\-选项]\n"));
}

#[test]
fn accepts_fenced_json_responses() {
    let document = PreparedDocument::prepare(".SH NAME\ntest\n").unwrap();
    let response = "```json\n{\"translations\":[{\"id\":0,\"text\":\"名称\"},{\"id\":1,\"text\":\"测试\"}]}\n```";
    let restored = document.apply_response(response).unwrap();
    assert!(restored.contains(".SH 名称\n测试\n"));
}

#[test]
fn rejects_model_generated_roff_escapes() {
    let document = PreparedDocument::prepare(".SH NAME\ntest\n").unwrap();
    let response = json!({
        "translations": [
            {"id": 0, "text": "名称"},
            {"id": 1, "text": "测试\\fB伪造"}
        ]
    });
    let error = document.apply_response(&response.to_string()).unwrap_err();
    assert!(error.contains("unexpected roff escape"), "error: {error}");
}

#[test]
fn neutralizes_newlines_in_model_translations() {
    let document = PreparedDocument::prepare(".SH NAME\nplain\n").unwrap();
    let response = json!({
        "translations": [
            {"id": 0, "text": "名称\n.SH INJECTED"},
            {"id": 1, "text": "开头\n.SH INJECTED\n'SH ALSO_INJECTED\n.B evil"}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(
        restored.contains(".SH 名称 .SH INJECTED\n"),
        "restored:\n{restored}"
    );
    assert!(
        restored.contains("开头 .SH INJECTED 'SH ALSO_INJECTED .B evil\n"),
        "restored:\n{restored}"
    );
    assert!(restored.lines().all(|line| line != ".SH INJECTED"));
    assert!(restored.lines().all(|line| line != ".B evil"));
}

#[test]
fn escapes_leading_control_characters_in_paragraph_translations() {
    let document = PreparedDocument::prepare(".SH NAME\nplain\n").unwrap();
    for translated in [".SH INJECTED", "  'SH INJECTED"] {
        let response = json!({
            "translations": [
                {"id": 0, "text": "名称"},
                {"id": 1, "text": translated}
            ]
        });
        let restored = document.apply_response(&response.to_string()).unwrap();
        let body = restored.strip_prefix(".SH 名称\n").unwrap();
        assert!(body.starts_with("\\&"), "restored:\n{restored}");
        assert!(
            body.lines().all(|line| !line.starts_with(['.', '\''])),
            "restored:\n{restored}"
        );
    }
}

#[test]
fn extracts_translation_from_json_response() {
    let body = r#"{"choices":[{"message":{"role":"assistant","content":"译文"}}]}"#;
    assert_eq!(extract_translation(body.as_bytes()).unwrap(), "译文");
}
