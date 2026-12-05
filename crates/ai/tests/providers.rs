use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use codecursor_ai::{
    parse_response, request_body, AiClient, AiConfig, AiError, AiProvider, ChatMessage,
};

fn messages() -> Vec<ChatMessage> {
    vec![ChatMessage::user("Which files form cycles?")]
}

#[test]
fn builds_provider_specific_bodies() {
    let mut config = AiConfig::ollama();
    config.model = "llama3.2".to_string();
    let body = request_body(AiProvider::Ollama, &config, &messages());
    assert_eq!(body["model"], "llama3.2");
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(body["options"]["num_predict"], 800);

    let config = AiConfig::default().with_provider(AiProvider::OpenAiCompatible);
    let body = request_body(AiProvider::OpenAiCompatible, &config, &messages());
    assert_eq!(body["max_tokens"], 800);
    assert!(body.get("options").is_none());
}

#[test]
fn decodes_both_provider_shapes() {
    let ollama = "{\"message\":{\"role\":\"assistant\",\"content\":\"src/a.ts <-> src/b.ts\"}}";
    assert_eq!(
        parse_response(AiProvider::Ollama, ollama).unwrap(),
        "src/a.ts <-> src/b.ts"
    );

    let openai = "{\"choices\":[{\"message\":{\"role\":\"assistant\",\"content\":\"src/c.ts\"}}]}";
    assert_eq!(
        parse_response(AiProvider::OpenAiCompatible, openai).unwrap(),
        "src/c.ts"
    );

    let groq = "{\"choices\":[{\"message\":{\"content\":\"hot spot: src/d.ts\"}}]}";
    assert_eq!(
        parse_response(AiProvider::Groq, groq).unwrap(),
        "hot spot: src/d.ts"
    );

    assert!(parse_response(AiProvider::Ollama, "{\"message\":{}}").is_err());
    assert!(parse_response(AiProvider::Ollama, "not json").is_err());
}

#[test]
fn talks_http_to_a_local_server() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("addr").port();
    let (sender, receiver) = mpsc::channel::<String>();
    let handle = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("connection");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut request = String::new();
        let mut content_length = 0usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse().unwrap_or(0);
                }
            }
            request.push_str(&line);
        }
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body).expect("body");
        request.push_str(&String::from_utf8_lossy(&body));
        let _ = sender.send(request);

        let response_body =
            "{\"message\":{\"role\":\"assistant\",\"content\":\"Two files form a cycle.\"}}";
        let mut stream = stream;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).expect("write");
        stream.flush().expect("flush");
    });

    let config = AiConfig {
        enabled: true,
        provider: AiProvider::Ollama,
        base_url: format!("http://127.0.0.1:{}", port),
        model: "test-model".to_string(),
        ..AiConfig::default()
    };
    let client = AiClient::new(config).expect("client");
    let completion = client.complete(&messages()).expect("completion");
    assert_eq!(completion.text, "Two files form a cycle.");
    assert_eq!(completion.provider, "ollama");
    assert_eq!(completion.model, "test-model");

    let request = receiver.recv().expect("captured request");
    assert!(request.starts_with("POST /api/chat HTTP/1.1"));
    assert!(request.contains("\"model\":\"test-model\""));
    assert!(request.contains("Which files form cycles?"));
    handle.join().expect("server thread");
}

#[test]
fn refuses_disabled_and_https_configurations() {
    let client = AiClient::new(AiConfig::default()).expect("client");
    assert!(matches!(
        client.complete(&messages()),
        Err(AiError::Disabled)
    ));

    let config = AiConfig {
        enabled: true,
        ..AiConfig::default().with_provider(AiProvider::Groq)
    };
    let client = AiClient::new(config).expect("client");
    let error = client.complete(&messages()).expect_err("https refused");
    match error {
        AiError::Transport(codecursor_ai::HttpError::TlsUnsupported(_)) => {}
        other => panic!("unexpected error: {}", other),
    }

    let bad = AiConfig {
        base_url: String::new(),
        ..AiConfig::default()
    };
    assert!(AiClient::new(bad).is_err());
}
