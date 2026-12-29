//! Request mapping scenarios for the Penpot write RPCs and the team listing:
//! MCP tool name plus arguments become one Penpot main-API RPC request.

mod support;

use std::sync::Arc;

use penpotter_adapter_penpot::PenpotDispatcher;
use penpotter_core::ToolDispatcher;
use serde_json::{json, Value};

use support::RecordingHttp;

fn call(dispatcher: &PenpotDispatcher, name: &str, args: Value) -> Value {
    dispatcher.call(name, &args, &json!({}), None)
}

fn rejecting_http() -> Arc<RecordingHttp> {
    Arc::new(RecordingHttp::ok(json!({})))
}

#[test]
fn get_teams_sends_an_empty_body() {
    let http = Arc::new(RecordingHttp::ok(json!([])));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_teams", json!({}));

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/get-teams");
    assert_eq!(calls[0].body, json!({}));
}

#[test]
fn get_teams_rejects_arguments() {
    let http = Arc::new(RecordingHttp::ok(json!([])));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(&dispatcher, "penpot_get_teams", json!({"teamId": "team-1"}));

    assert!(support::is_error(&result));
    assert!(http.calls().is_empty());
}

#[test]
fn create_project_maps_team_id_and_name() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "project-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_create_project",
        json!({"teamId": "team-1", "name": "Design system"}),
    );

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/create-project");
    assert_eq!(
        calls[0].body,
        json!({"team-id": "team-1", "name": "Design system"})
    );
}

#[test]
fn rename_project_maps_project_id_and_name() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "project-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_rename_project",
        json!({"projectId": "project-1", "name": "Renamed"}),
    );

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/rename-project");
    assert_eq!(
        calls[0].body,
        json!({"id": "project-1", "name": "Renamed"})
    );
}

#[test]
fn delete_project_and_file_send_only_the_identifier() {
    let http = Arc::new(RecordingHttp::ok(json!({})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let _ = call(
        &dispatcher,
        "penpot_delete_project",
        json!({"projectId": "project-1"}),
    );
    let _ = call(
        &dispatcher,
        "penpot_delete_file",
        json!({"fileId": "file-1"}),
    );

    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/delete-project");
    assert_eq!(calls[0].body, json!({"id": "project-1"}));
    assert_eq!(calls[1].url, "https://penpot.test/api/rpc/command/delete-file");
    assert_eq!(calls[1].body, json!({"id": "file-1"}));
}

#[test]
fn create_file_maps_project_id_and_name() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "file-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_create_file",
        json!({"projectId": "project-1", "name": "Landing page"}),
    );

    assert!(!support::is_error(&result));
    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/create-file");
    assert_eq!(
        calls[0].body,
        json!({"project-id": "project-1", "name": "Landing page"})
    );
}

#[test]
fn create_file_passes_the_optional_shared_flag() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "file-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_create_file",
        json!({"projectId": "project-1", "name": "Library", "isShared": true}),
    );

    assert!(!support::is_error(&result));
    assert_eq!(
        http.calls()[0].body,
        json!({"project-id": "project-1", "name": "Library", "is-shared": true})
    );
}

#[test]
fn create_file_rejects_a_non_boolean_shared_flag() {
    let http = rejecting_http();
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_create_file",
        json!({"projectId": "project-1", "name": "Library", "isShared": "yes"}),
    );

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("isShared"));
    assert!(http.calls().is_empty());
}

#[test]
fn rename_file_and_duplicate_file_map_the_file_id() {
    let http = Arc::new(RecordingHttp::ok(json!({"id": "file-1"})));
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let _ = call(
        &dispatcher,
        "penpot_rename_file",
        json!({"fileId": "file-1", "name": "Renamed file"}),
    );
    let _ = call(
        &dispatcher,
        "penpot_duplicate_file",
        json!({"fileId": "file-1"}),
    );

    let calls = http.calls();
    assert_eq!(calls[0].url, "https://penpot.test/api/rpc/command/rename-file");
    assert_eq!(
        calls[0].body,
        json!({"id": "file-1", "name": "Renamed file"})
    );
    assert_eq!(calls[1].url, "https://penpot.test/api/rpc/command/duplicate-file");
    assert_eq!(calls[1].body, json!({"file-id": "file-1"}));
}

#[test]
fn a_name_longer_than_the_penpot_limit_is_rejected() {
    let http = rejecting_http();
    let dispatcher = support::dispatcher(Arc::clone(&http));
    let too_long = "n".repeat(251);

    let result = call(
        &dispatcher,
        "penpot_rename_file",
        json!({"fileId": "file-1", "name": too_long}),
    );

    assert!(support::is_error(&result));
    let text = support::text_of(&result);
    assert!(text.contains("contract.invalid_arguments"), "{text}");
    assert!(text.contains("250"), "{text}");
    assert!(http.calls().is_empty());
}

#[test]
fn a_missing_name_is_rejected_for_rename_commands() {
    let http = rejecting_http();
    let dispatcher = support::dispatcher(Arc::clone(&http));

    let result = call(
        &dispatcher,
        "penpot_rename_project",
        json!({"projectId": "p-1"}),
    );

    assert!(support::is_error(&result));
    assert!(support::text_of(&result).contains("name"));
    assert!(http.calls().is_empty());
}

/// One valid argument set per command, so the name round-trip is proven all
/// the way to the recorded RPC request.
fn valid_arguments(command: penpotter_adapter_penpot::PenpotCommand) -> Value {
    use penpotter_adapter_penpot::PenpotCommand as C;
    match command {
        C::GetFile | C::DuplicateFile | C::DeleteFile => json!({"fileId": "file-1"}),
        C::GetProjectFiles | C::DeleteProject => json!({"projectId": "project-1"}),
        C::GetProjects => json!({"teamId": "team-1"}),
        C::GetTeams => json!({}),
        C::SearchFiles => json!({"teamId": "team-1", "searchTerm": "landing"}),
        C::CreateFile => json!({"projectId": "project-1", "name": "Landing page"}),
        C::RenameFile => json!({"fileId": "file-1", "name": "Renamed"}),
        C::CreateProject => json!({"teamId": "team-1", "name": "Design"}),
        C::RenameProject => json!({"projectId": "project-1", "name": "Renamed"}),
    }
}

#[test]
fn every_command_reaches_its_rpc_endpoint() {
    use penpotter_adapter_penpot::PenpotCommand;

    for command in PenpotCommand::ALL {
        let http = Arc::new(RecordingHttp::ok(json!({})));
        let dispatcher = support::dispatcher(Arc::clone(&http));

        let result = dispatcher.call(command.tool_name(), &valid_arguments(command), &json!({}), None);

        assert!(
            !support::is_error(&result),
            "{} was rejected: {}",
            command.tool_name(),
            support::text_of(&result)
        );
        let calls = http.calls();
        assert_eq!(calls.len(), 1, "{} made no request", command.tool_name());
        assert!(
            calls[0].url.ends_with(&format!("/api/rpc/command/{}", command.rpc_name())),
            "{} posted to {}",
            command.tool_name(),
            calls[0].url
        );
    }
}

#[test]
fn the_frozen_catalog_offers_exactly_the_commands_plus_the_identity_tool() {
    use penpotter_adapter_penpot::PenpotCommand;

    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/tool-catalog.json"
    ))
    .expect("catalog fixture readable");
    let catalog: Value = serde_json::from_str(&raw).expect("catalog fixture is json");
    let listed: Vec<String> = catalog
        .as_array()
        .expect("catalog is an array")
        .iter()
        .map(|entry| entry["name"].as_str().expect("tool name").to_string())
        .collect();

    for command in PenpotCommand::ALL {
        assert!(
            listed.iter().any(|name| name == command.tool_name()),
            "catalog is missing {}",
            command.tool_name()
        );
    }
    for name in &listed {
        let known = name == "penpotter_info"
            || PenpotCommand::from_tool_name(name).is_some()
            || penpotter_adapter_penpot::shapes::is_tool(name)
            || penpotter_adapter_penpot::library::is_tool(name);
        assert!(known, "catalog advertises {name} without an adapter command");
    }
}
