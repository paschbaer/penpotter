//! Request mapping scenarios: MCP tool name plus arguments become one Penpot
//! main-API RPC request.

mod support;

use std::sync::{Arc, Mutex};

use penpotter_adapter_penpot::PenpotDispatcher;
use penpotter_core::progress::ProgressSink;
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

fn call(dispatcher: &PenpotDispatcher, name: &str, args: Value) -> Value {
    dispatcher.call(name, &args, &json!({}), None)
}

#[test]
fn get_projects_posts_to_the_main_rpc_endpoint_with_the_token() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "team-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_projects", json!({"teamId": "team-1"}));

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/get-projects");
    assert_eq!(calls[0].token, "tok-123");
    assert_eq!(calls[0].body, json!({"team-id": "team-1"}));
}

#[test]
fn get_file_maps_the_camel_case_argument_to_the_kebab_case_body() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "file-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "file-1"}));

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/get-file");
    assert_eq!(calls[0].body, json!({"file-id": "file-1"}));
}

#[test]
fn get_project_files_maps_the_project_id() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "project-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_get_project_files",
        json!({"projectId": "project-1"}),
    );

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(
        calls[0].url,
        "https://penpot.test/api/rpc/command/get-project-files"
    );
    assert_eq!(calls[0].body, json!({"project-id": "project-1"}));
}

#[test]
fn search_files_passes_the_optional_search_term() {
    let http = Arc::new(RecordingHttp::ok(json!({"files": []})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_search_files",
        json!({"teamId": "team-1", "searchTerm": "landing"}),
    );

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/search-files");
    assert_eq!(
        calls[0].body,
        json!({"team-id": "team-1", "search-term": "landing"})
    );
}

#[test]
fn search_files_without_a_term_omits_the_search_term_key() {
    let http = Arc::new(RecordingHttp::ok(json!({"files": []})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_search_files", json!({"teamId": "team-1"}));

    assert!(!support::is_error(&result));
    assert_eq!(http.calls()[0].body, json!({"team-id": "team-1"}));
}

#[test]
fn a_blank_search_term_counts_as_absent() {
    let http = Arc::new(RecordingHttp::ok(json!({"files": []})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_search_files",
        json!({"teamId": "team-1", "searchTerm": "   "}),
    );

    assert!(!support::is_error(&result), "{}", support::text_of(&result));
    assert_eq!(http.calls()[0].body, json!({"team-id": "team-1"}));
}

#[test]
fn a_missing_required_argument_is_an_invalid_arguments_result() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_projects", json!({}));

    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("teamId"), "{text}");
    assert!(http.calls().is_empty(), "the transport must not be called");
}

#[test]
fn a_blank_required_argument_is_rejected() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_file", json!({"fileId": "   "}));

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("fileId"));
    assert!(http.calls().is_empty());
}

#[test]
fn an_unknown_argument_is_rejected_instead_of_being_dropped() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_get_file",
        json!({"fileId": "file-1", "verbose": true}),
    );

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("verbose"));
    assert!(http.calls().is_empty());
}

#[test]
fn non_object_arguments_are_rejected() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_file", json!(["file-1"]));

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("JSON object"));
    assert!(http.calls().is_empty());
}

#[test]
fn an_unknown_tool_name_is_a_tool_not_found_result() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_does_not_exist", json!({}));

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("contract.unsupported_function"));
    assert!(http.calls().is_empty());
}

#[test]
fn progress_events_bracket_the_request() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(http);
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&seen);
    let sink: ProgressSink = Arc::new(move |event| {
        recorder
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(event.message);
    });

    let _ = dispatcher.call(
        "penpot_get_file",
        &json!({"fileId": "file-1"}),
        &json!({}),
        Some(sink),
    );

    let messages = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    assert_eq!(messages.len(), 2, "messages: {messages:?}");
    assert!(messages[0].contains("get-file"), "{messages:?}");
    assert!(messages[1].contains("HTTP 200"), "{messages:?}");
}
