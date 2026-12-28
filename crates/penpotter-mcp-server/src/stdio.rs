//! stdio transport: newline-delimited JSON-RPC over the shared wire dispatch.
//! - undecodable JSON lines get a -32700 parse-error frame (id null),
//! - foreign notifications are NEVER answered,
//! - no unwrap on the IO path — a broken stdout ends the loop cleanly.

use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use penpotter_core::progress::{ProgressSink, ProgressSinkFactory};
use penpotter_core::ToolDispatcher;
use serde_json::Value;

use crate::progress_stream::progress_notification;
use crate::wire;

/// Handling of ONE stdin line: invalid JSON -> -32700 frame, notifications ->
/// silence, otherwise the shared dispatch.
pub fn handle_line(tools: &Value, dispatcher: &Arc<dyn ToolDispatcher>, line: &str) -> Option<Value> {
    handle_line_with_progress(tools, dispatcher, line).response
}

/// One dispatched stdin line, split into the notification lines the progress
/// path produced and the canonical dispatch frame.
pub struct LineDispatch {
    /// progress notification payloads in emission order (each one a complete,
    /// separately parseable JSON document).
    pub notifications: Vec<String>,
    /// The canonical dispatch frame; `None` for notifications/blank lines.
    pub response: Option<Value>,
}

/// [`handle_line`] with the progress sink installed.
///
/// The sink buffers framed notifications instead of writing: stdio dispatch is
/// synchronous and single-flight per line, so buffering then writing them
/// before the response preserves emission order without a second writer.
pub fn handle_line_with_progress(
    tools: &Value,
    dispatcher: &Arc<dyn ToolDispatcher>,
    line: &str,
) -> LineDispatch {
    if line.trim().is_empty() {
        return LineDispatch {
            notifications: Vec::new(),
            response: None,
        };
    }
    let Ok(req) = serde_json::from_str::<Value>(line) else {
        return LineDispatch {
            notifications: Vec::new(),
            response: Some(wire::parse_error_frame()),
        };
    };
    let buffered: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let factory: ProgressSinkFactory = {
        let buffered = Arc::clone(&buffered);
        Arc::new(move |token: Value| -> ProgressSink {
            let buffered = Arc::clone(&buffered);
            // Non-panicking/non-blocking like the SSE sink: a poisoned lock
            // drops the frame instead of unwinding through the dispatch.
            Arc::new(move |event| {
                let payload = progress_notification(&token, &event);
                if let Ok(mut lines) = buffered.lock() {
                    lines.push(payload);
                }
            })
        })
    };
    let response = wire::handle_request_with_progress(tools, dispatcher, &req, Some(factory));
    let notifications = buffered
        .lock()
        .map(|mut lines| std::mem::take(&mut *lines))
        .unwrap_or_default();
    LineDispatch {
        notifications,
        response,
    }
}

/// The stdio main loop. Returns when stdin closes or stdout breaks.
pub fn run(dispatcher: &Arc<dyn ToolDispatcher>, tools: &Value) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    run_over(&mut stdin.lock(), &mut stdout, dispatcher, tools);
}

/// The transport loop over an explicit reader/writer pair: newline-delimited
/// JSON-RPC in, responses out; returns at EOF or when the writer breaks.
pub fn run_over<R: BufRead, W: Write>(
    input: &mut R,
    output: &mut W,
    dispatcher: &Arc<dyn ToolDispatcher>,
    tools: &Value,
) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        let dispatch = handle_line_with_progress(tools, dispatcher, &line);
        // progress notifications are complete protocol lines emitted BEFORE the
        // canonical response — never folded into it.
        let mut write_failed = false;
        for notification in &dispatch.notifications {
            if writeln!(output, "{notification}").is_err() || output.flush().is_err() {
                write_failed = true;
                break;
            }
        }
        if write_failed {
            break;
        }
        let Some(response) = dispatch.response else {
            continue;
        };
        // Never panic on the IO path — a closed stdout ends the loop.
        if writeln!(output, "{response}").is_err() || output.flush().is_err() {
            break;
        }
    }
}
