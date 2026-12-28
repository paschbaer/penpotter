//! Argument mapping: MCP camelCase arguments → kebab-case Penpot RPC bodies.
//!
//! Every builder validates its keys against the Penpot schema: unknown
//! arguments are rejected instead of being forwarded, and a `name` is limited
//! to 1..=250 characters (Penpot's own `:name` schema).
//!
//! The exact body keys are pinned by `penpotter-spike --probe-rpcs` /
//! `--probe-shapes`: Penpot's `params-validation` answer names the required
//! parameter of every RPC (`get-file (id)`, `delete-file (id)`,
//! `delete-project (id)`, `duplicate-file (file-id)`, …).

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

use crate::rpc::PenpotCommand;

/// Maximum length of a Penpot `name` field.
pub const NAME_MAX_CHARS: usize = 250;

/// Maps the arguments of one command onto its RPC body.
pub fn build_body(command: PenpotCommand, args: &Value) -> Result<Value, PenpotterError> {
    let empty = Map::new();
    let map = match args {
        Value::Null => &empty,
        Value::Object(map) => map,
        _ => return Err(invalid(command, "arguments must be a JSON object")),
    };
    match command {
        PenpotCommand::GetFile => id_body(command, map, "fileId", "id"),
        PenpotCommand::GetProjectFiles => id_body(command, map, "projectId", "project-id"),
        PenpotCommand::GetProjects => id_body(command, map, "teamId", "team-id"),
        PenpotCommand::GetTeams => {
            check_keys(command, map, &[])?;
            Ok(json!({}))
        }
        PenpotCommand::SearchFiles => {
            check_keys(command, map, &["teamId", "searchTerm"])?;
            let mut body = json!({ "team-id": required_string(command, map, "teamId")? });
            if let Some(term) = optional_string(command, map, "searchTerm")? {
                body["search-term"] = json!(term);
            }
            Ok(body)
        }
        PenpotCommand::CreateFile => {
            check_keys(command, map, &["projectId", "name", "isShared"])?;
            let mut body = json!({
                "project-id": required_string(command, map, "projectId")?,
                "name": required_name(command, map)?,
            });
            if let Some(shared) = optional_bool(command, map, "isShared")? {
                body["is-shared"] = json!(shared);
            }
            Ok(body)
        }
        PenpotCommand::RenameFile => named_body(command, map, "fileId", "id"),
        PenpotCommand::DuplicateFile => id_body(command, map, "fileId", "file-id"),
        PenpotCommand::DeleteFile => id_body(command, map, "fileId", "id"),
        PenpotCommand::CreateProject => {
            check_keys(command, map, &["teamId", "name"])?;
            Ok(json!({
                "team-id": required_string(command, map, "teamId")?,
                "name": required_name(command, map)?,
            }))
        }
        PenpotCommand::RenameProject => named_body(command, map, "projectId", "id"),
        PenpotCommand::DeleteProject => id_body(command, map, "projectId", "id"),
    }
}

/// Body of a command that takes exactly one identifier.
fn id_body(
    command: PenpotCommand,
    map: &Map<String, Value>,
    arg: &str,
    key: &str,
) -> Result<Value, PenpotterError> {
    check_keys(command, map, &[arg])?;
    let mut body = Map::new();
    body.insert(key.to_string(), json!(required_string(command, map, arg)?));
    Ok(Value::Object(body))
}

/// Body of a rename command: identifier plus the new name.
fn named_body(
    command: PenpotCommand,
    map: &Map<String, Value>,
    arg: &str,
    key: &str,
) -> Result<Value, PenpotterError> {
    check_keys(command, map, &[arg, "name"])?;
    let mut body = Map::new();
    body.insert(key.to_string(), json!(required_string(command, map, arg)?));
    body.insert("name".to_string(), json!(required_name(command, map)?));
    Ok(Value::Object(body))
}

fn invalid(command: PenpotCommand, message: &str) -> PenpotterError {
    PenpotterError::new(
        ErrorCode::InvalidArguments,
        format!("{}: {message}", command.tool_name()),
        false,
    )
}

fn check_keys(
    command: PenpotCommand,
    map: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), PenpotterError> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(command, &format!("unknown argument {key}")));
        }
    }
    Ok(())
}

fn required_string(
    command: PenpotCommand,
    map: &Map<String, Value>,
    key: &str,
) -> Result<String, PenpotterError> {
    match map.get(key) {
        None | Some(Value::Null) => Err(invalid(
            command,
            &format!("missing required argument {key}"),
        )),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value.clone()),
        Some(_) => Err(invalid(
            command,
            &format!("argument {key} must be a non-empty string"),
        )),
    }
}

fn required_name(
    command: PenpotCommand,
    map: &Map<String, Value>,
) -> Result<String, PenpotterError> {
    let name = required_string(command, map, "name")?;
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(invalid(
            command,
            &format!("argument name must be at most {NAME_MAX_CHARS} characters"),
        ));
    }
    Ok(name)
}

fn optional_string(
    command: PenpotCommand,
    map: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, PenpotterError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value.trim().is_empty() => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(invalid(
            command,
            &format!("argument {key} must be a string"),
        )),
    }
}

fn optional_bool(
    command: PenpotCommand,
    map: &Map<String, Value>,
    key: &str,
) -> Result<Option<bool>, PenpotterError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(invalid(
            command,
            &format!("argument {key} must be a boolean"),
        )),
    }
}
