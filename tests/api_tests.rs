use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use woman::config::Config;
use woman::translator;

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

#[test]
fn translates_through_openai_compatible_endpoint() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let request = read_request(&mut stream);
        let (headers, body) = request.split_once("\r\n\r\n").unwrap();

        assert!(headers.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(
            headers
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key")
        );

        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["model"], "test-model");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][1]["role"], "user");
        assert!(
            body["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains(".TH TEST 1")
        );
        assert!(body.get("thinking").is_none());
        assert!(body.get("reasoning_effort").is_none());

        let event = |data: &str| format!("data: {}\n\n", data);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{}{}{}{}",
            event(r#"{"choices":[{"delta":{"role":"assistant"}}]}"#),
            event(r#"{"choices":[{"delta":{"content":"你好"}}]}"#),
            event(r#"{"choices":[{"delta":{"content":"世界"}}]}"#),
            event("[DONE]"),
        );
        stream.write_all(response.as_bytes()).unwrap();
        stream.flush().unwrap();
    });

    let api_url = format!("http://{}/v1/", address);
    let config = Config {
        active_model: "test-model".to_string(),
        api_key: "test-key".to_string(),
        api_url: api_url.clone(),
    };

    let translated = translator::translate_man_page(
        ".TH TEST 1\n.SH NAME\ntest\n",
        "zh_CN.UTF-8",
        &config,
        &api_url,
    )
    .unwrap();
    assert!(translated.contains("你好世界"));

    server.join().unwrap();
}
