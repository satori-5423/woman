use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use woman::config::{Config, ReasoningEffort, ThinkingMode};
use woman::translation::document::PreparedDocument;
use woman::{models, translation};

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn read_request(stream: &mut std::net::TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];

    loop {
        let count = stream.read(&mut buffer).unwrap();
        assert!(count > 0, "connection closed before request was complete");
        request.extend_from_slice(&buffer[..count]);

        let Some(header_end) = find_bytes(&request, b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&request[..header_end]);
        let content_length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().unwrap())
            })
            .unwrap_or(0);

        if request.len() >= header_end + 4 + content_length {
            return String::from_utf8(request).unwrap();
        }
    }
}

fn segments_json(user_content: &str) -> Value {
    let mut json = user_content
        .split_once("SEGMENTS_JSON:\n")
        .expect("missing segment JSON section")
        .1;
    if let Some((segments, _)) = json.split_once("\n\nA previous translation attempt") {
        json = segments;
    }
    serde_json::from_str(json).unwrap()
}

fn mock_segment_translations(body: &Value) -> String {
    let user_content = body["messages"][1]["content"].as_str().unwrap();
    let request = segments_json(user_content);
    let segments = request["segments"].as_array().unwrap();
    let translations: Vec<Value> = segments
        .iter()
        .map(|segment| {
            json!({
                "id": segment["id"],
                "text": format!("译:{}", segment["text"].as_str().unwrap())
            })
        })
        .collect();
    serde_json::to_string(&json!({ "translations": translations })).unwrap()
}

fn mock_translation(
    provider: &'static str,
    api_key: &str,
    configure: impl FnOnce(&mut Config) + Send + 'static,
    check_request: impl FnOnce(&str, &Value) + Send + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = read_request(&mut stream);
        let (headers, body) = request.split_once("\r\n\r\n").unwrap();
        let body: Value = serde_json::from_str(body).unwrap();
        check_request(headers, &body);

        let content = mock_segment_translations(&body);
        let middle = content.len() / 2;
        let first = &content[..middle];
        let second = &content[middle..];
        let event = |data: Value| format!("data: {}\n\n", data);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{}{}{}{}",
            event(json!({"choices":[{"delta":{"role":"assistant"}}]})),
            event(json!({"choices":[{"delta":{"content": first}}]})),
            event(json!({"choices":[{"delta":{"content": second}}]})),
            "data: [DONE]\n\n",
        );
        stream.write_all(response.as_bytes()).unwrap();
        stream.flush().unwrap();
    });

    let api_url = format!("http://{}/v1/", address);
    let mut config = Config {
        provider: provider.to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    configure(&mut config);
    let provider_impl = models::resolve_provider(provider).unwrap();
    let translated = translation::translate_man_page(
        ".TH TEST 1\n.SH NAME\ntest\n",
        "zh_CN.UTF-8",
        &config,
        provider_impl,
        &api_url,
        api_key,
    )
    .unwrap();

    server.join().unwrap();
    translated
}

#[test]
fn translates_segments_through_openai_compatible_endpoint() {
    let translated = mock_translation(
        "openai",
        "test-key",
        |_| {},
        |headers, body| {
            let headers = headers.to_ascii_lowercase();
            assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
            assert!(headers.contains("authorization: bearer test-key"));
            assert!(headers.contains("user-agent: woman/"));
            assert!(!headers.contains("x-opencode-session:"));

            assert_eq!(body["model"], "test-model");
            assert_eq!(body["stream"], true);
            assert_eq!(body["messages"][0]["role"], "system");
            assert_eq!(body["messages"][1]["role"], "user");

            let user_content = body["messages"][1]["content"].as_str().unwrap();
            assert!(user_content.contains("ORIGINAL_MAN_SOURCE:\n.TH TEST 1"));
            let request = segments_json(user_content);
            let segments_json = serde_json::to_string(&request).unwrap();
            assert!(!segments_json.contains(".TH TEST 1"));
            assert_eq!(request["locale"], "zh_CN.UTF-8");
            let texts: Vec<_> = request["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|segment| segment["text"].as_str().unwrap())
                .collect();
            assert_eq!(texts, ["NAME", "test"]);
            assert!(body.get("thinking").is_none());
            assert!(body.get("reasoning_effort").is_none());
        },
    );
    assert!(translated.contains(".SH 译:NAME"));
    assert!(translated.contains("译:test"));
}

#[test]
fn adds_deepseek_options_only_for_deepseek_provider() {
    mock_translation(
        "deepseek",
        "test-key",
        |config| {
            config.thinking = ThinkingMode::Enabled;
            config.reasoning_effort = ReasoningEffort::High;
        },
        |_, body| {
            assert_eq!(body["thinking"]["type"], "enabled");
            assert_eq!(body["reasoning_effort"], "high");
        },
    );

    mock_translation(
        "deepseek",
        "test-key",
        |_| {},
        |_, body| {
            assert_eq!(body["thinking"]["type"], "disabled");
            assert!(body.get("reasoning_effort").is_none());
        },
    );
}

#[test]
fn adds_thinking_options_for_opencode_go() {
    mock_translation(
        "opencode-go",
        "go-key",
        |config| {
            config.thinking = ThinkingMode::Enabled;
            config.reasoning_effort = ReasoningEffort::High;
        },
        |_, body| {
            assert_eq!(body["thinking"]["type"], "enabled");
            assert_eq!(body["reasoning_effort"], "high");
        },
    );

    mock_translation(
        "opencode-go",
        "go-key",
        |_| {},
        |_, body| {
            assert_eq!(body["thinking"]["type"], "disabled");
            assert!(body.get("reasoning_effort").is_none());
        },
    );
}

#[test]
fn uses_native_ollama_chat_with_context() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = read_request(&mut stream);
        let (headers, body) = request.split_once("\r\n\r\n").unwrap();
        let headers = headers.to_ascii_lowercase();
        assert!(headers.starts_with("post /api/chat http/1.1"));
        assert!(!headers.contains("authorization:"));

        let body: Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["model"], "test-model");
        assert_eq!(body["stream"], false);
        assert_eq!(body["think"], false);
        assert_eq!(body["options"]["num_ctx"], 32768);
        assert_eq!(body["options"]["temperature"], 0.0);
        assert_eq!(body["messages"][0]["role"], "system");
        let content = mock_segment_translations(&body);
        let response = serde_json::to_string(&json!({
            "message": {"role": "assistant", "content": content},
            "done": true
        }))
        .unwrap();

        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.len(),
            response
        )
        .unwrap();
        stream.flush().unwrap();
    });

    let api_url = format!("http://{}/v1", address);
    let config = Config {
        provider: "ollama".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ollama_context: 32768,
        ..Config::default()
    };
    let provider = models::resolve_provider("ollama").unwrap();
    let translated = translation::translate_man_page(
        ".TH TEST 1\n.SH NAME\ntest\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "",
    )
    .unwrap();
    assert!(translated.contains(".SH 译:NAME"));
    assert!(translated.contains("译:test"));
    server.join().unwrap();
}

#[test]
fn sends_opencode_session_header() {
    mock_translation(
        "opencode-go",
        "go-key",
        |_| {},
        |headers, _| {
            let headers = headers.to_ascii_lowercase();
            assert!(headers.contains("authorization: bearer go-key"));
            assert!(headers.contains("x-opencode-session: woman-"));
        },
    );
}

#[test]
fn omitted_segments_survive_full_translation_pipeline_verbatim() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = read_request(&mut stream);
        let (headers, body) = request.split_once("\r\n\r\n").unwrap();
        assert!(headers.starts_with("POST /v1/chat/completions"));
        let body: Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["model"], "test-model");
        let content = r#"{"translations":[]}"#;
        let response = serde_json::to_string(&json!({
            "choices": [{"message": {"role": "assistant", "content": content}}]
        }))
        .unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.len(),
            response
        )
        .unwrap();
        stream.flush().unwrap();
    });

    let long_line = format!("{}end.", "word ".repeat(25));
    let source = format!(
        ".TH KEEP 1\n.SH DESCRIPTION\n{long_line}\n.PP\nKeep   two    spaces\tand\ttabs   here   \n.nf\n  nf   exact\tline   \n.fi\nText with trailing\\ \n.PP\nNext paragraph.\n"
    );
    let api_url = format!("http://{}/v1", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        &source,
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert!(translated.contains(&long_line));
    assert!(translated.contains("Keep   two    spaces\tand\ttabs   here   \n"));
    assert!(translated.contains("  nf   exact\tline   \n"));
    assert!(translated.contains("Text with trailing\\ \n.PP\n.na\nNext paragraph.\n"));
}

#[test]
fn splits_large_documents_across_bounded_requests() {
    let mut source = String::from(".TH BIG 1\n.SH NAME\nbig\n.SH DESCRIPTION\n");
    for index in 0..1200 {
        source.push_str(&format!(".PP\nParagraph {index}: {}\n", "word ".repeat(18)));
    }
    let document = PreparedDocument::prepare(&source).unwrap();
    let total_segments = serde_json::from_str::<Value>(
        &document.request_json("zh_CN.UTF-8").unwrap(),
    )
    .unwrap()["segments"]
        .as_array()
        .unwrap()
        .len();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);

    let server = thread::spawn(move || {
        let mut seen = HashSet::new();
        let mut request_count = 0;
        while seen.len() < total_segments {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let user_content = body["messages"][1]["content"].as_str().unwrap();
            let request = segments_json(user_content);
            let segments = request["segments"].as_array().unwrap();
            recorded
                .lock()
                .unwrap()
                .push((segments.len(), user_content.len()));
            for segment in segments {
                seen.insert(segment["id"].as_u64().unwrap() as usize);
            }

            let mut content: Value =
                serde_json::from_str(&mock_segment_translations(&body)).unwrap();
            if request_count == 0 {
                assert!(!user_content.contains("TERMINOLOGY_GLOSSARY"));
                content["glossary"] = json!({"pipeline": "管道"});
            } else {
                assert!(
                    user_content.contains("\"pipeline\":\"管道\""),
                    "missing established glossary: {user_content}"
                );
                assert!(!user_content.contains("\"pipeline\":\"管线\""));
                if request_count > 1 {
                    assert!(
                        user_content.contains("\"shell\":\"shell\""),
                        "missing self-mapped glossary term: {user_content}"
                    );
                }
                content["glossary"] = json!({"pipeline": "管线", "shell": "shell"});
            }
            request_count += 1;
            let content = content.to_string();
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        &source,
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    let requests = requests.lock().unwrap();
    assert!(requests.len() > 1);
    assert!(requests.iter().all(|(count, _)| *count > 0));
    assert!(
        requests.iter().all(|(_, length)| *length < 110_000),
        "request sizes: {requests:?}"
    );
    assert!(translated.contains(".SH 译:NAME"));
    assert!(translated.contains(".SH 译:DESCRIPTION"));
    assert!(translated.contains("译:Paragraph 0:"));
    assert!(translated.contains("译:Paragraph 1199:"));
}

#[test]
fn splits_invalid_chunk_responses_and_merges_retried_segments() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);

    let server = thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let user_content = body["messages"][1]["content"].as_str().unwrap();
            let request = segments_json(user_content);
            let ids: Vec<usize> = request["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|segment| segment["id"].as_u64().unwrap() as usize)
                .collect();
            recorded.lock().unwrap().push(ids.clone());
            let content = if ids.len() > 1 {
                "{\"translations\":[".to_string()
            } else {
                mock_segment_translations(&body)
            };
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        ".SH NAME\ntest\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert_eq!(
        *requests.lock().unwrap(),
        vec![vec![0, 1], vec![0], vec![1]]
    );
    assert!(translated.contains(".SH 译:NAME"));
    assert!(translated.contains("译:test"));
}

#[test]
fn salvages_valid_segments_and_retries_only_invalid_ones() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);

    let server = thread::spawn(move || {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let user_content = body["messages"][1]["content"].as_str().unwrap();
            let request = segments_json(user_content);
            let ids: Vec<usize> = request["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|segment| segment["id"].as_u64().unwrap() as usize)
                .collect();
            recorded.lock().unwrap().push(ids);
            let content = if attempt == 0 {
                json!({
                    "translations": [
                        {"id": 0, "text": "名称"},
                        {"id": 1, "text": "测试 [[7]]"}
                    ]
                })
                .to_string()
            } else {
                mock_segment_translations(&body)
            };
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        ".SH NAME\ntest\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert_eq!(*requests.lock().unwrap(), vec![vec![0, 1], vec![1]]);
    assert!(translated.contains(".SH 名称"));
    assert!(translated.contains("译:test"));
}

#[test]
fn batches_invalid_segments_into_one_retry_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);

    let server = thread::spawn(move || {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let user_content = body["messages"][1]["content"].as_str().unwrap();
            let request = segments_json(user_content);
            let ids: Vec<usize> = request["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|segment| segment["id"].as_u64().unwrap() as usize)
                .collect();
            recorded.lock().unwrap().push(ids.clone());
            let content =
                if attempt == 0 {
                    json!({
                        "translations": [
                            {"id": 0, "text": "名称"},
                            {"id": 1, "text": "粗体"},
                            {"id": 2, "text": "测试"},
                            {"id": 3, "text": "普通 [[9]]"}
                        ]
                    })
                    .to_string()
                } else {
                    assert_eq!(ids, [1, 3]);
                    assert!(user_content.contains(
                        "Segment 1 failed validation: missing placeholders [[0]], [[1]]"
                    ));
                    assert!(user_content.contains(
                        "Segment 3 failed validation: placeholders were used incorrectly"
                    ));
                    json!({
                        "translations": [
                            {"id": 1, "text": "[[0]]粗体[[1]]"},
                            {"id": 3, "text": "普通"}
                        ]
                    })
                    .to_string()
                };
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        ".SH NAME\n\\fBbold\\fR\n.PP\ntest\n.PP\nplain\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert_eq!(
        *requests.lock().unwrap(),
        vec![vec![0, 1, 2, 3], vec![1, 3]]
    );
    assert!(translated.contains(".SH 名称"));
    assert!(translated.contains("\\fB粗体\\fR"));
    assert!(translated.contains("普通"));
    assert!(!translated.contains("plain"));
}

#[test]
fn retry_prompt_reports_missing_placeholder_ids() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let user_content = body["messages"][1]["content"].as_str().unwrap();
            let content = if attempt == 0 {
                json!({
                    "translations": [
                        {"id": 0, "text": "名称"},
                        {"id": 1, "text": "粗体"}
                    ]
                })
                .to_string()
            } else {
                assert!(
                    user_content.contains("missing placeholders [[0]], [[1]]"),
                    "user content: {user_content}"
                );
                json!({
                    "translations": [{"id": 1, "text": "[[0]]粗体[[1]]"}]
                })
                .to_string()
            };
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        ".SH NAME\n\\fBbold\\fR\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert!(translated.contains(".SH 名称"));
    assert!(translated.contains("\\fB粗体\\fR"));
}

#[test]
fn retries_a_single_segment_after_an_invalid_response() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let content = if attempt == 0 {
                "not json".to_string()
            } else {
                mock_segment_translations(&body)
            };
            let response = serde_json::to_string(&json!({
                "choices": [{"message": {"role": "assistant", "content": content}}]
            }))
            .unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        provider: "openai".to_string(),
        active_model: "test-model".to_string(),
        api_url: api_url.clone(),
        ..Config::default()
    };
    let provider = models::resolve_provider("openai").unwrap();
    let translated = translation::translate_man_page(
        ".SH NAME\n",
        "zh_CN.UTF-8",
        &config,
        provider,
        &api_url,
        "test-key",
    )
    .unwrap();
    server.join().unwrap();

    assert!(translated.contains(".SH 译:NAME\n"));
}
