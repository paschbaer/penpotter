//! RPC catalog: tool name → Penpot main-API command.
//!
//! The argument mapping lives in [`crate::body`]: MCP arguments are camelCase
//! (`teamId`, `fileId`, …), Penpot expects kebab-case RPC parameters
//! (`team-id`, `file-id`, …).

use penpotter_core::PenpotterError;
use serde_json::Value;

/// The Penpot main-API commands this adapter exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenpotCommand {
    GetFile,
    GetProjectFiles,
    GetProjects,
    GetTeams,
    SearchFiles,
    CreateFile,
    RenameFile,
    DuplicateFile,
    DeleteFile,
    CreateProject,
    RenameProject,
    DeleteProject,
}

impl PenpotCommand {
    /// Every command, in catalog order.
    pub const ALL: [PenpotCommand; 12] = [
        PenpotCommand::GetFile,
        PenpotCommand::GetProjectFiles,
        PenpotCommand::GetProjects,
        PenpotCommand::GetTeams,
        PenpotCommand::SearchFiles,
        PenpotCommand::CreateFile,
        PenpotCommand::RenameFile,
        PenpotCommand::DuplicateFile,
        PenpotCommand::DeleteFile,
        PenpotCommand::CreateProject,
        PenpotCommand::RenameProject,
        PenpotCommand::DeleteProject,
    ];

    /// The Penpot RPC name (path segment below `/api/main/`).
    pub fn rpc_name(self) -> &'static str {
        match self {
            PenpotCommand::GetFile => "get-file",
            PenpotCommand::GetProjectFiles => "get-project-files",
            PenpotCommand::GetProjects => "get-projects",
            PenpotCommand::GetTeams => "get-teams",
            PenpotCommand::SearchFiles => "search-files",
            PenpotCommand::CreateFile => "create-file",
            PenpotCommand::RenameFile => "rename-file",
            PenpotCommand::DuplicateFile => "duplicate-file",
            PenpotCommand::DeleteFile => "delete-file",
            PenpotCommand::CreateProject => "create-project",
            PenpotCommand::RenameProject => "rename-project",
            PenpotCommand::DeleteProject => "delete-project",
        }
    }

    /// The MCP tool name that maps onto this command.
    pub fn tool_name(self) -> &'static str {
        match self {
            PenpotCommand::GetFile => "penpot_get_file",
            PenpotCommand::GetProjectFiles => "penpot_get_project_files",
            PenpotCommand::GetProjects => "penpot_get_projects",
            PenpotCommand::GetTeams => "penpot_get_teams",
            PenpotCommand::SearchFiles => "penpot_search_files",
            PenpotCommand::CreateFile => "penpot_create_file",
            PenpotCommand::RenameFile => "penpot_rename_file",
            PenpotCommand::DuplicateFile => "penpot_duplicate_file",
            PenpotCommand::DeleteFile => "penpot_delete_file",
            PenpotCommand::CreateProject => "penpot_create_project",
            PenpotCommand::RenameProject => "penpot_rename_project",
            PenpotCommand::DeleteProject => "penpot_delete_project",
        }
    }

    /// Resolves an MCP tool name; `None` when the name is not a Penpot command.
    pub fn from_tool_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.tool_name() == name)
    }

    /// True for commands that create, rename, duplicate or delete Penpot
    /// objects.
    pub fn mutates(self) -> bool {
        matches!(
            self,
            PenpotCommand::CreateFile
                | PenpotCommand::RenameFile
                | PenpotCommand::DuplicateFile
                | PenpotCommand::DeleteFile
                | PenpotCommand::CreateProject
                | PenpotCommand::RenameProject
                | PenpotCommand::DeleteProject
        )
    }
}

/// Maps MCP arguments onto the kebab-case Penpot RPC body.
pub fn build_body(command: PenpotCommand, args: &Value) -> Result<Value, PenpotterError> {
    crate::body::build_body(command, args)
}
