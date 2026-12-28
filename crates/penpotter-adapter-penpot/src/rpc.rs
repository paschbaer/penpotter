//! RPC catalog: tool name → Penpot main-API command, and argument mapping.
//!
//! Penpot RPC parameters are kebab-case (`team-id`, `file-id`, …); the MCP
//! argument names are camelCase (`teamId`, `fileId`, …). Unknown arguments are
//! rejected instead of being dropped silently.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

/// The Penpot main-API commands this adapter exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenpotCommand {
    GetFile,
    GetProjectFiles,
    GetProjects,
    SearchFiles,
}

impl PenpotCommand {
    /// Every command, in catalog order.
    pub const ALL: [PenpotCommand; 4] = [
        PenpotCommand::GetFile,
        PenpotCommand::GetProjectFiles,
        PenpotCommand::GetProjects,
        PenpotCommand::SearchFiles,
    ];

    /// The Penpot RPC name (path segment below `/api/main/`).
    pub fn rpc_name(self) -> &'static str {
        match self {
            PenpotCommand::GetFile => "get-file",
            PenpotCommand::GetProjectFiles => "get-project-files",
            PenpotCommand::GetProjects => "get-projects",
            PenpotCommand::SearchFiles => "search-files",
        }
    }

    /// The MCP tool name that maps onto this command.
    pub fn tool_name(self) -> &'static str {
        match self {
            PenpotCommand::GetFile => "penpot_get_file",
            PenpotCommand::GetProjectFiles => "penpot_get_project_files",
            PenpotCommand::GetProjects => "penpot_get_projects",
            PenpotCommand::SearchFiles => "penpot_search_files",
        }
    }

    /// Resolves an MCP tool name; `None` when the name is not a Penpot command.
    pub fn from_tool_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.tool_name() == name)
    }
}

/// Maps MCP arguments onto the kebab-case Penpot RPC body.
pub fn build_body(command: PenpotCommand, args: &Value) -> Result<Value, PenpotterError> {
    let empty = Map::new();
    let map = match args {
        Value::Null => &empty,
        Value::Object(map) => map,
        _ => return Err(invalid(command, "arguments must be a JSON object")),
    };
    match command {
        PenpotCommand::GetFile => {
            check_keys(command, map, &["fileId"])?;
            Ok(json!({ "file-id": required_string(command, map, "fileId")? }))
        }
        PenpotCommand::GetProjectFiles => {
            check_keys(command, map, &["projectId"])?;
            Ok(json!({ "project-id": required_string(command, map, "projectId")? }))
        }
        PenpotCommand::GetProjects => {
            check_keys(command, map, &["teamId"])?;
            Ok(json!({ "team-id": required_string(command, map, "teamId")? }))
        }
        PenpotCommand::SearchFiles => {
            check_keys(command, map, &["teamId", "searchTerm"])?;
            let mut body = json!({ "team-id": required_string(command, map, "teamId")? });
            if let Some(term) = optional_string(command, map, "searchTerm")? {
                body["search-term"] = json!(term);
            }
            Ok(body)
        }
    }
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

fn optional_string(
    command: PenpotCommand,
    map: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, PenpotterError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.clone())),
        Some(_) => Err(invalid(
            command,
            &format!("argument {key} must be a non-empty string"),
        )),
    }
}
