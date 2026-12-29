//! Request/response scenarios of the reqwest transport against a loopback
//! one-shot HTTP server (plain HTTP: no TLS, no external network).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::mpsc;
use std::time::Duration;

use penpotter_adapter_penpot::{BodyEncoding, PenpotHttp, PenpotRequest, ReqwestTransport, TransportError};
use serde_json::{json, Value};

struct OneShot {
    addr: SocketAddr,
    seen: mpsc::Receiver<String>,
}

/// Binds a loopback server that answers exactly one request: it captures the
/// raw request, waits `delay`, then writes `response`.
fn one_shot(response: String, delay: Duration) -> OneShot {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let mut buffer = [0u8; 8192];
        let read = stream.read(&mut buffer).unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        let _ = tx.send(request);
        std::thread::sleep(delay);
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    });
    OneShot { addr, seen: rx }
}

fn client(timeout_ms: u64) -> ReqwestTransport {
    ReqwestTransport::new(Duration::from_millis(timeout_ms)).expect("client builds")
}

fn request(addr: SocketAddr) -> PenpotRequest {
    PenpotRequest {
        url: format!("http://{addr}/api/rpc/command/get-projects"),
        token: "tok-abc".to_string(),
        body: json!({ "teamId": "team-1" }),
        encoding: BodyEncoding::Json,
        accept: BodyEncoding::Json,
    }
}

fn http_response(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn a_successful_call_sends_the_token_header_and_decodes_the_body() {
    let body = r#"{"projects":[{"id":"p-1"}]}"#;
    let server = one_shot(http_response("200 OK", body), Duration::ZERO);
    let req = request(server.addr);

    let response = client(5_000).post_json(&req).expect("transport answers");

    assert_eq!(response.status, 200);
    assert_eq!(response.body, json!({ "projects": [{ "id": "p-1" }] }));
    let raw = server.seen.recv().expect("request captured").to_lowercase();
    assert!(
        raw.contains("authorization: token tok-abc"),
        "missing token header: {raw}"
    );
    assert!(raw.contains("content-type: application/json"), "{raw}");
    assert!(raw.contains("/api/rpc/command/get-projects"), "{raw}");
    assert!(
        raw.contains("accept: application/json"),
        "content negotiation must force plain JSON: {raw}"
    );
    assert!(raw.contains("\"teamid\":\"team-1\""), "{raw}");
}

#[test]
fn every_request_sends_the_x_client_header() {
    let server = one_shot(http_response("200 OK", "{}"), Duration::ZERO);

    let _ = client(5_000)
        .post_json(&request(server.addr))
        .expect("transport answers");

    let raw = server.seen.recv().expect("request captured").to_lowercase();
    assert!(
        raw.contains("x-client: penpotter"),
        "penpot's client-header-check middleware needs x-client: {raw}"
    );
}

#[test]
fn an_unauthorized_answer_keeps_the_status_and_the_penpot_error_body() {
    let body = r#"{"type":"authentication","code":"invalid-token"}"#;
    let server = one_shot(http_response("401 Unauthorized", body), Duration::ZERO);

    let response = client(5_000)
        .post_json(&request(server.addr))
        .expect("transport answers");

    assert_eq!(response.status, 401);
    assert_eq!(response.body["type"], json!("authentication"));
    assert_eq!(response.body["code"], json!("invalid-token"));
}

#[test]
fn a_non_json_error_body_is_kept_as_text() {
    let server = one_shot(
        "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 11\r\nConnection: close\r\n\r\nbad gateway"
            .to_string(),
        Duration::ZERO,
    );

    let response = client(5_000)
        .post_json(&request(server.addr))
        .expect("transport answers");

    assert_eq!(response.status, 502);
    assert_eq!(response.body, json!("bad gateway"));
}

#[test]
fn a_successful_answer_without_json_is_a_protocol_error() {
    let server = one_shot(
        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".to_string(),
        Duration::ZERO,
    );

    let error = client(5_000)
        .post_json(&request(server.addr))
        .expect_err("non-JSON success body");

    match error {
        TransportError::Protocol(message) => assert!(message.contains("200"), "{message}"),
        other => panic!("expected Protocol, got {other:?}"),
    }
}

#[test]
fn an_empty_body_decodes_to_null() {
    let server = one_shot(
        "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n".to_string(),
        Duration::ZERO,
    );

    let response = client(5_000)
        .post_json(&request(server.addr))
        .expect("transport answers");

    assert_eq!(response.status, 204);
    assert_eq!(response.body, Value::Null);
}

#[test]
fn a_slow_answer_is_reported_as_a_timeout() {
    let server = one_shot(http_response("200 OK", "{}"), Duration::from_millis(600));

    let error = client(150)
        .post_json(&request(server.addr))
        .expect_err("timeout");

    assert!(
        matches!(error, TransportError::Timeout(_)),
        "expected Timeout, got {error:?}"
    );
}

#[test]
fn a_token_that_cannot_be_a_header_value_is_a_protocol_error() {
    let transport = client(1_000);
    let req = PenpotRequest {
        url: "http://127.0.0.1:1/api/rpc/command/get-projects".to_string(),
        token: "bad\ntoken".to_string(),
        body: json!({}),
        encoding: BodyEncoding::Json,
        accept: BodyEncoding::Json,
    };

    let error = transport.post_json(&req).expect_err("invalid header value");

    assert!(
        matches!(error, TransportError::Protocol(_)),
        "expected Protocol, got {error:?}"
    );
}

#[test]
fn a_redirect_is_not_followed_and_keeps_its_status() {
    let server = one_shot(
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            .to_string(),
        Duration::ZERO,
    );

    let response = client(5_000)
        .post_json(&request(server.addr))
        .expect("a 3xx answer is not a transport failure");

    assert_eq!(response.status, 302);
    assert_eq!(response.body, Value::Null);
}

#[test]
fn a_response_above_the_size_limit_is_rejected() {
    use penpotter_adapter_penpot::MAX_RESPONSE_BYTES;

    let body = format!("\"{}\"", "x".repeat(MAX_RESPONSE_BYTES));
    let server = one_shot(http_response("200 OK", &body), Duration::ZERO);

    let error = client(5_000)
        .post_json(&request(server.addr))
        .expect_err("oversized body");

    assert!(
        matches!(error, TransportError::TooLarge(_)),
        "expected TooLarge, got {error:?}"
    );
}
