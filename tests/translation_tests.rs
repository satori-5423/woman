use serde_json::{Value, json};
use woman::translation::document::PreparedDocument;
use woman::translation::parse::{extract_translation, is_sse_done_line, parse_sse_stream};

fn tr_args(msgid: &str, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    woman::i18n::tr_args(msgid, &args)
}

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
    let prefix = woman::i18n::tr("Failed to parse streaming response: {}")
        .split("{}")
        .next()
        .unwrap()
        .to_string();
    assert!(error.contains(&prefix), "error: {error}");
}

#[test]
fn rejects_non_json_non_sse_response() {
    for body in [&b"not json at all"[..], b"<html>bad gateway</html>", b""] {
        let error = extract_translation(body).unwrap_err();
        assert!(
            error.contains(&woman::i18n::tr(
                "Failed to parse API response: expected a JSON chat completion or SSE stream"
            )),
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
            "[[0]][[1]]a[[2]]",
            "Include all.",
            "code   block",
            "allbox;",
            "l l.",
            "A\tB"
        ]
    );

    let response = json!({
        "translations": [
            {"id": "0", "text": "名称"},
            {"id": 1, "text": "测试 [[0]] 示例"},
            {"id": "2", "text": "描述"},
            {"id": 3, "text": "这是 [[0]]粗体[[1]] 文本，跨行使用 [[2]] 选项。"},
            {"id": 4, "text": null},
            {"id": 5, "text": "包含全部。"},
            {"id": 6, "text": null},
            {"id": 7, "text": null},
            {"id": 8, "text": null},
            {"id": 9, "text": null}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(restored.contains(".SH 名称\n"));
    assert!(restored.contains("测试 \\- 示例\n"));
    assert!(restored.contains("这是 \\fB粗体\\fR 文本，跨行使用 \\- 选项。\n"));
    assert!(restored.contains(".TP\n.BR \\-a\n包含全部。\n"));
    assert!(restored.contains(".nf\ncode   block\n.fi\n"));
    assert!(restored.contains("A\tB\n.TE\n"));
}

#[test]
fn lets_model_decide_plain_next_line_tags() {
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
    assert_eq!(texts, ["OPTIONS", "-a, --all", "Include all entries."]);

    let restored = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"选项"},{"id":1,"text":null},{"id":2,"text":"包含所有条目。"}]}"#,
        )
        .unwrap();
    assert!(restored.contains(".SH 选项\n.TP\n-a, --all\n包含所有条目。\n"));

    let source = ".SH DESCRIPTION\n.TP\nNetwork, IPC, and UTS namespaces\nDescription text.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let restored = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"描述"},{"id":1,"text":"网络、IPC 和 UTS 命名空间"},{"id":2,"text":"说明文字。"}]}"#,
        )
        .unwrap();
    assert!(
        restored.contains(".TP\n网络、IPC 和 UTS 命名空间\n说明文字。\n"),
        "restored:\n{restored}"
    );
}

#[test]
fn translates_ambiguous_roff_escapes_with_placeholders() {
    let source = ".SH NAME\n\
A \\X'tty: link https://example.com'\\fBnumeric mode\\fP\\X'tty: link' is from \\*(``digits\\*(''.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(
        segments[1]["text"],
        "A [[0]][[1]]numeric mode[[2]][[3]] is from [[4]]digits[[5]]."
    );

    let response = json!({
        "translations": [
            {"id": 0, "text": "名称"},
            {"id": 1, "text": "甲 [[0]][[1]]数字模式[[2]][[3]] 来自 [[4]]数字[[5]]。"}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(restored.contains(
        ".SH 名称\n甲 \\X'tty: link https://example.com'\\fB数字模式\\fP\\X'tty: link' 来自 \\*(``数字\\*(''。\n"
    ));
}

#[test]
fn joins_line_continuations_and_inline_font_macros() {
    let source = ".SH NAME\nThe close-on-\\c\n.IR exec\nflag.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    assert_eq!(segments[1]["text"], "The close-on-[[0]]exec[[1]] flag.");

    let restored = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"close-on-[[0]]exec[[1]] 标志。"}]}"#,
        )
        .unwrap();
    assert!(restored.contains(".SH 名称\nclose-on-\\fIexec\\fP 标志。\n"));

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":null}]}"#)
        .unwrap();
    assert!(restored.contains(".SH 名称\nThe close-on-\\c\n.IR exec\nflag.\n"));
}

#[test]
fn groups_body_after_untagged_ip_and_hp() {
    for macro_name in [".IP", ".HP"] {
        let source = format!(
            ".SH TEST\n{macro_name}\nThis is the first part,\nand this is the second part.\n"
        );
        let document = PreparedDocument::prepare(&source).unwrap();
        let request: Value =
            serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
        let segments = request["segments"].as_array().unwrap();
        let texts: Vec<_> = segments
            .iter()
            .map(|segment| segment["text"].as_str().unwrap())
            .collect();
        assert_eq!(
            texts,
            [
                "TEST",
                "This is the first part, and this is the second part."
            ],
            "macro: {macro_name}"
        );

        let restored = document
            .apply_response(
                r#"{"translations":[{"id":0,"text":"测试"},{"id":1,"text":"这是第一部分，这是第二部分。"}]}"#,
            )
            .unwrap();
        assert!(
            restored.contains(&format!(
                ".SH 测试\n{macro_name}\n这是第一部分，这是第二部分。\n"
            )),
            "macro: {macro_name}, restored:\n{restored}"
        );
    }
}

#[test]
fn treats_tq_as_a_next_line_tag() {
    let source = ".SH TEST\n.TQ\nsupplementary tag\nbody text.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let texts: Vec<_> = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["TEST", "supplementary tag", "body text."]);
}

#[test]
fn leaves_font_macro_with_trailing_backslash_unconverted() {
    let source = ".SH DESCRIPTION\n.B foo\\\nbar next line.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let texts: Vec<_> = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["DESCRIPTION", "bar next line."]);

    let kept = document.apply_response(r#"{"translations":[]}"#).unwrap();
    assert_eq!(kept, source);

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"描述"},{"id":1,"text":"下一行。"}]}"#)
        .unwrap();
    assert!(
        restored.contains(".B foo\\\n下一行。\n"),
        "restored:\n{restored}"
    );
    assert!(!restored.contains("\\fP"), "restored:\n{restored}");
}

#[test]
fn preserves_crlf_and_missing_final_newline() {
    let source = ".TH CR 1\r\n.SH NAME\r\ncrlf line";
    let document = PreparedDocument::prepare(source).unwrap();
    let kept = document.apply_response(r#"{"translations":[]}"#).unwrap();
    assert_eq!(kept, source);

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"CRLF 行"}]}"#)
        .unwrap();
    assert_eq!(restored, ".TH CR 1\r\n.SH 名称\r\nCRLF 行");

    let with_na = woman::translation::formatting::insert_no_adjust(&restored);
    assert_eq!(with_na, ".TH CR 1\r\n.na\r\n.SH 名称\r\n.na\r\nCRLF 行");
}

#[test]
fn translates_prose_in_font_macros_and_keeps_syntax_verbatim() {
    let source = ".SH NAME\n.TP\n.B Example Get current allowed UUIDs list\n.IR \"The following sections are informative.\"\n.TP\n.BR \"unsigned long long\" .\n.nf\n  code   block\n.fi\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    let texts: Vec<_> = segments
        .iter()
        .map(|segment| segment["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        texts,
        [
            "NAME",
            "[[0]]Example Get current allowed UUIDs list[[1]]",
            "[[0]]The following sections are informative.[[1]]",
            "[[0]]unsigned long long[[1]].[[2]]",
            "code   block"
        ]
    );

    let response = json!({
        "translations": [
            {"id": 0, "text": "名称"},
            {"id": 1, "text": "[[0]]示例：获取当前允许的 UUID 列表[[1]]"},
            {"id": 2, "text": "[[0]]以下各节仅供参考。[[1]]"}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(restored.contains("\\fB示例：获取当前允许的 UUID 列表\\fP\n"));
    assert!(restored.contains("\\fI以下各节仅供参考。\\fP\n"));
    assert!(restored.contains(".TP\n.BR \"unsigned long long\" .\n"));
    assert!(
        restored.contains(".nf\n  code   block\n.fi\n"),
        "restored:\n{restored}"
    );
}

#[test]
fn rejects_broken_placeholders_and_keeps_omitted_segments() {
    let document = PreparedDocument::prepare(".SH NAME\n\\fBbold\\fR\n").unwrap();
    let error = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"粗体"}]}"#)
        .unwrap_err();
    assert_eq!(
        error,
        tr_args("missing placeholder in translation segment {}", &["1"])
    );

    let error = document
        .apply_response(
            r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":"[[7]]粗体[[0]]"}]}"#,
        )
        .unwrap_err();
    assert_eq!(
        error,
        tr_args(
            "unexpected placeholder [[{}]] in translation segment {}",
            &["7", "1"]
        )
    );

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"}]}"#)
        .unwrap();
    assert!(restored.contains(".SH 名称\n\\fBbold\\fR\n"));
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
fn rejects_malformed_placeholder_shaped_tokens() {
    let document = PreparedDocument::prepare(".SH NAME\nplain\n").unwrap();
    for text in ["[[-1]]", "[[abc]]", "[[[abc]]"] {
        let response = json!({
            "translations": [
                {"id": 0, "text": "名称"},
                {"id": 1, "text": text}
            ]
        });
        let error = document.apply_response(&response.to_string()).unwrap_err();
        assert_eq!(
            error,
            tr_args("malformed placeholder in translation segment {}", &["1"]),
            "text: {text}"
        );
    }
}

#[test]
fn handles_literal_double_brackets_and_keep_decisions() {
    let document = PreparedDocument::prepare(".SH NAME\nUse [[foo]] and ]] here\n").unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    assert_eq!(segments[1]["text"], "Use [[0]][foo[[1]]] and [[2]]] here");

    let response = json!({
        "translations": [
            {"id": 0, "text": "名称"},
            {"id": 1, "text": "使用 [[0]][foo[[1]]] 和 [[2]]] 这里"}
        ]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(restored.contains(".SH 名称\n使用 [[foo]] 和 ]] 这里\n"));

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"名称"},{"id":1,"text":null}]}"#)
        .unwrap();
    assert!(restored.contains(".SH 名称\nUse [[foo]] and ]] here\n"));
}

#[test]
fn accepts_fenced_json_responses() {
    let document = PreparedDocument::prepare(".SH NAME\ntest\n").unwrap();
    let response = "```json\n{\"translations\":[{\"id\":0,\"text\":\"名称\"},{\"id\":1,\"text\":\"测试\"}]}\n```";
    let restored = document.apply_response(response).unwrap();
    assert!(restored.contains(".SH 名称\n测试\n"));
}

#[test]
fn preserves_line_continuation_after_font_macros() {
    let source = ".SH DESCRIPTION\n.B Bash\ncan be configured to be\n.SM POSIX\\c\n-conformant by default.\n.PP\n.B GLOBIGNORE\\c\n\\&.\n.PP\n.BR foo \\c\nafter.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let translations: Vec<Value> = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| json!({"id": segment["id"], "text": segment["text"]}))
        .collect();
    let restored = document
        .apply_response(&json!({"translations": translations}).to_string())
        .unwrap();
    assert!(!restored.contains("\\c"), "restored:\n{restored}");
    assert!(
        restored.contains("\\s-1POSIX\\s+1-conformant by default.\n"),
        "restored:\n{restored}"
    );
    assert!(
        restored.contains("\\fBGLOBIGNORE\\fP\\&.\n"),
        "restored:\n{restored}"
    );
    assert!(
        restored.contains("\\fBfoo\\fR\\fPafter.\n"),
        "restored:\n{restored}"
    );
}

#[test]
fn preserves_omitted_content_and_escaped_trailing_spaces() {
    let long_line = format!("{}end.", "word ".repeat(25));
    let source = format!(
        ".TH KEEP 1\n.SH DESCRIPTION\n{long_line}\n.PP\nKeep   two    spaces\tand\ttabs   here   \n.nf\n  nf   exact\tline   \n.fi\nText with trailing\\ \n.PP\nNext paragraph.\n"
    );
    let document = PreparedDocument::prepare(&source).unwrap();
    let restored = document.apply_response(r#"{"translations":[]}"#).unwrap();
    assert_eq!(restored, source);

    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segment = request["segments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|segment| {
            segment["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("Text with trailing"))
        })
        .unwrap();
    assert_eq!(segment["text"], "Text with trailing[[0]]");
    let response = json!({
        "translations": [{"id": segment["id"], "text": "文本结尾[[0]]"}]
    });
    let restored = document.apply_response(&response.to_string()).unwrap();
    assert!(
        restored.contains("文本结尾\\ \n.PP\nNext paragraph.\n"),
        "restored:\n{restored}"
    );
}

#[test]
fn extracts_small_font_macro_text() {
    let source = ".SH NAME\n.SM POSIX\nis a standard.\n.PP\n.SB BOLD\ntext.\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let segments = request["segments"].as_array().unwrap();
    assert_eq!(segments[1]["text"], "[[0]]POSIX[[1]] is a standard.");
    assert_eq!(segments[2]["text"], "[[0]][[1]]BOLD[[2]][[3]] text.");
}

#[test]
fn lets_model_translate_plain_lines_in_protected_blocks() {
    let document = PreparedDocument::prepare(".SH TEST\n.nf\n  hello world\n.fi\n").unwrap();
    let request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    assert_eq!(request["segments"][1]["text"], "hello world");

    let restored = document
        .apply_response(r#"{"translations":[{"id":0,"text":"测试"},{"id":1,"text":"你好世界"}]}"#)
        .unwrap();
    assert!(restored.contains(".SH 测试\n.nf\n  你好世界\n.fi\n"));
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
    assert_eq!(
        error,
        tr_args(
            "translation segment {} contains an unexpected roff escape",
            &["1"]
        )
    );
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

#[test]
fn chunks_large_documents_with_matching_source_context() {
    let mut source = String::from(".TH BIG 1\n.SH NAME\nbig\n.SH DESCRIPTION\n");
    for index in 0..80 {
        source.push_str(&format!(
            ".PP\nParagraph {index} has enough words to make source lines meaningful.\n"
        ));
    }
    let document = PreparedDocument::prepare(&source).unwrap();
    let all_request: Value =
        serde_json::from_str(&document.request_json("zh_CN.UTF-8").unwrap()).unwrap();
    let total = all_request["segments"].as_array().unwrap().len();

    let chunks = document.chunks(800);
    assert!(chunks.len() > 1);
    assert_eq!(chunks.first().unwrap().start, 0);
    assert_eq!(chunks.last().unwrap().end, total);
    for pair in chunks.windows(2) {
        assert_eq!(pair[0].end, pair[1].start);
    }

    let mut ids = Vec::new();
    for chunk in &chunks {
        assert!(!chunk.source.is_empty());
        assert!(chunk.source.len() < source.len());
        let request: Value = serde_json::from_str(
            &document
                .request_json_range("zh_CN.UTF-8", chunk.start, chunk.end)
                .unwrap(),
        )
        .unwrap();
        let segments = request["segments"].as_array().unwrap();
        assert_eq!(segments.len(), chunk.end - chunk.start);
        ids.extend(
            segments
                .iter()
                .map(|segment| segment["id"].as_u64().unwrap() as usize),
        );
    }
    assert_eq!(ids, (0..total).collect::<Vec<_>>());
}

#[test]
fn keeps_full_source_context_for_small_documents() {
    let source = ".TH SMALL 1\n.SH NAME\nsmall\n";
    let document = PreparedDocument::prepare(source).unwrap();
    let chunks = document.chunks(1000);
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].start, 0);
    assert_eq!(chunks[0].source, source);
}
