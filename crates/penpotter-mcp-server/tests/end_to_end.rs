//! End-to-end scenario of the composed binary: stdio transport, frozen catalog
//! and the Penpot REST adapter wired against a loopback fake server (no TLS,
//! no external network).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Value};

/// One request as the fake Penpot endpoint saw it.
#[derive(Debug, Clone)]
struct Captured {
    request_line: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Captured {
    fn header(&self, name: &str) -> Option<&str> {
        let wanted = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(key, _)| key.to_ascii_lowercase() == wanted)
            .map(|(_, value)| value.as_str())
    }
}

/// Loopback HTTP endpoint that answers one request with a canned JSON body.
struct FakePenpot {
    base_url: String,
    captured: Arc<Mutex<Vec<Captured>>>,
}

impl FakePenpot {
    fn start(response_body: Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let captured = Arc::new(Mutex::new(Vec::new()));
        let captured_bg = Arc::clone(&captured);
        let payload = response_body.to_string();
        thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let request = read_request(&mut stream);
            if let Some(request) = request {
                captured_bg
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(request);
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                payload.len(),
                payload
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        Self {
            base_url: format!("http://{addr}"),
            captured,
        }
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<Captured> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 1024];
    let mut head_end = None;
    loop {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&buffer).to_string();
        if let Some(pos) = text.find("\r\n\r\n") {
            let length = text[..pos]
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|value| value.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            if buffer.len() >= pos + 4 + length {
                head_end = Some(pos);
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&buffer).to_string();
    let pos = head_end?;
    let head = &text[..pos];
    let body = text[pos + 4..].to_string();
    let mut lines = head.lines();
    let request_line = lines.next()?.to_string();
    let headers = lines
        .filter_map(|line| {
            line.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    Some(Captured {
        request_line,
        headers,
        body,
    })
}

#[test]
fn the_binary_serves_the_catalog_and_proxies_a_penpot_call_over_stdio() {
    let server = FakePenpot::start(json!([{"id": "team-1", "name": "Acme"}]));

    let mut child = Command::new(env!("CARGO_BIN_EXE_penpotter-mcp-server"))
        .env("PENPOTTER_PENPOT_BASE_URL", &server.base_url)
        .env("PENPOTTER_PENPOT_TOKEN", "tok-e2e")
        .env_remove("PENPOTTER_TRANSPORT")
        .env_remove("PENPOTTER_AUTH_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("penpotter-mcp-server spawns");

    {
        let stdin = child.stdin.as_mut().expect("stdin is piped");
        let requests = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                   "params": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                   "params": {"name": "penpot_get_teams", "arguments": {}}}),
        ];
        for request in requests {
            writeln!(stdin, "{request}").expect("write request line");
        }
        stdin.flush().expect("flush stdin");
    }
    // Closing stdin ends the stdio loop, so reading stdout to EOF cannot hang.
    drop(child.stdin.take());

    let mut output = String::new();
    child
        .stdout
        .take()
        .expect("stdout is piped")
        .read_to_string(&mut output)
        .expect("stdout readable");
    let status = child.wait().expect("child exits");
    assert!(status.success(), "binary exited with {status}");

    let lines: Vec<Value> = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("one JSON document per line"))
        .collect();
    assert_eq!(lines.len(), 3, "one answer per request: {output}");

    assert_eq!(lines[0]["result"]["serverInfo"]["name"], json!("penpotter"));
    assert_eq!(lines[0]["result"]["protocolVersion"], json!("2025-06-18"));

    let tools = lines[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert!(
        tools.iter().any(|tool| tool["name"] == json!("penpot_get_teams")),
        "the catalog advertises the Penpot tools"
    );

    let text = lines[2]["result"]["content"][0]["text"]
        .as_str()
        .expect("tool result text");
    let parsed: Value = serde_json::from_str(text).expect("result text is JSON");
    assert_eq!(parsed, json!([{"id": "team-1", "name": "Acme"}]));

    let captured = server
        .captured
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(captured.len(), 1, "exactly one Penpot request");
    assert!(
        captured[0]
            .request_line
            .starts_with("POST /api/rpc/command/get-teams "),
        "unexpected request line: {}",
        captured[0].request_line
    );
    assert_eq!(captured[0].header("authorization"), Some("Token tok-e2e"));
    assert_eq!(captured[0].body, "{}");
}
