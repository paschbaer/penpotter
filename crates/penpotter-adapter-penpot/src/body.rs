//! Argument mapping: MCP camelCase arguments → kebab-case Penpot RPC bodies.
//!
//! Every builder validates its keys against the Penpot schema: unknown
//! arguments are rejected instead of being forwarded, and a `name` is limited
//! to 1..=250 characters (Penpot's own `:name` schema). The validation itself
//! lives in [`crate::args`], shared with the semantic shape tools.
//!
//! The exact body keys are pinned by `penpotter-spike probe-rpcs` /
//! `probe-shapes`: Penpot's `params-validation` answer names the required
//! parameter of every RPC (`get-file (id)`, `delete-file (id)`,
//! `delete-project (id)`, `duplicate-file (file-id)`, …).

use penpotter_core::PenpotterError;
use serde_json::{json, Map, Value};

use crate::args::Args;
use crate::rpc::PenpotCommand;

/// Maps the arguments of one command onto its RPC body.
pub fn build_body(command: PenpotCommand, args: &Value) -> Result<Value, PenpotterError> {
    let args = Args::new(command.tool_name(), args)?;
    match command {
        PenpotCommand::GetFile => id_body(&args, "fileId", "id"),
        PenpotCommand::GetProjectFiles => id_body(&args, "projectId", "project-id"),
        PenpotCommand::GetProjects => id_body(&args, "teamId", "team-id"),
        PenpotCommand::GetTeams => {
            args.allow(&[])?;
            Ok(json!({}))
        }
        PenpotCommand::SearchFiles => {
            args.allow(&["teamId", "searchTerm"])?;
            let mut body = json!({ "team-id": args.required_string("teamId")? });
            if let Some(term) = args.optional_string("searchTerm")? {
                body["search-term"] = json!(term);
            }
            Ok(body)
        }
        PenpotCommand::CreateFile => {
            args.allow(&["projectId", "name", "isShared"])?;
            let mut body = json!({
                "project-id": args.required_string("projectId")?,
                "name": args.required_name()?,
            });
            if let Some(shared) = args.optional_bool("isShared")? {
                body["is-shared"] = json!(shared);
            }
            Ok(body)
        }
        PenpotCommand::RenameFile => named_body(&args, "fileId", "id"),
        PenpotCommand::DuplicateFile => id_body(&args, "fileId", "file-id"),
        PenpotCommand::DeleteFile => id_body(&args, "fileId", "id"),
        PenpotCommand::CreateProject => {
            args.allow(&["teamId", "name"])?;
            Ok(json!({
                "team-id": args.required_string("teamId")?,
                "name": args.required_name()?,
            }))
        }
        PenpotCommand::RenameProject => named_body(&args, "projectId", "id"),
        PenpotCommand::DeleteProject => id_body(&args, "projectId", "id"),
    }
}

/// Body of a command that takes exactly one identifier.
fn id_body(args: &Args, arg: &str, key: &str) -> Result<Value, PenpotterError> {
    args.allow(&[arg])?;
    let mut body = Map::new();
    body.insert(key.to_string(), json!(args.required_string(arg)?));
    Ok(Value::Object(body))
}

/// Body of a rename command: identifier plus the new name.
fn named_body(args: &Args, arg: &str, key: &str) -> Result<Value, PenpotterError> {
    args.allow(&[arg, "name"])?;
    let mut body = Map::new();
    body.insert(key.to_string(), json!(args.required_string(arg)?));
    body.insert("name".to_string(), json!(args.required_name()?));
    Ok(Value::Object(body))
}
