//! The `penpot_list_library` tool: the library metadata of one file — colors,
//! typographies, components and token sets — projected from the same
//! `get-file` answer the shape tools read.
//!
//! A design file carries hundreds of colors, so the answer is bounded per
//! section: every section reports how many entries the file holds, how many
//! came back and whether the list was cut. Token sets are summarised by type,
//! set and item count — the token values themselves stay in the file.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::files;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 1] = ["penpot_list_library"];

/// Default and maximum number of items one section answers.
pub const DEFAULT_LIMIT: usize = 50;
pub const MAX_LIMIT: usize = 200;

/// One section of the library answer a caller can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Colors,
    Typographies,
    Components,
    Tokens,
}

/// Every section with its include name, in the order the default answer and
/// the error message list them — the one source for the default set.
const SECTIONS: [(&str, Section); 4] = [
    ("colors", Section::Colors),
    ("typographies", Section::Typographies),
    ("components", Section::Components),
    ("tokens", Section::Tokens),
];

/// Whether `name` is one of this module's tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs one library tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_list_library" => list_library(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a library tool"),
            false,
        )),
    }
}

/// The requested library sections of one file.
fn list_library(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_list_library", args)?;
    args.allow(&["fileId", "include", "limit"])?;
    let file_id = args.required_string("fileId")?;
    let sections = requested_sections(&args)?;
    let limit = args.optional_limit("limit", DEFAULT_LIMIT, MAX_LIMIT)?;

    let file = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&file)?;
    let mut payload = Map::new();
    payload.insert("fileId".to_string(), json!(revision.id));
    payload.insert("revn".to_string(), json!(revision.revn));
    for section in sections {
        let (key, value) = match section {
            Section::Colors => ("colors", color_section(&file, limit)?),
            Section::Typographies => ("typographies", typography_section(&file, limit)?),
            Section::Components => ("components", component_section(&file, limit)?),
            Section::Tokens => ("tokens", token_section(&file, limit)?),
        };
        payload.insert(key.to_string(), value);
    }
    Ok(Value::Object(payload))
}

/// The sections an `include` selector asks for; an absent or empty selector is
/// every section, an unknown name an invalid argument.
fn requested_sections(args: &Args) -> Result<Vec<Section>, PenpotterError> {
    let Some(values) = args.optional_string_list("include")? else {
        return Ok(SECTIONS.iter().map(|(_, section)| *section).collect());
    };
    let mut out: Vec<Section> = Vec::with_capacity(values.len());
    for value in values {
        let Some((_, section)) = SECTIONS
            .iter()
            .find(|(name, _)| *name == value.as_str())
        else {
            let allowed: Vec<&str> = SECTIONS.iter().map(|(name, _)| *name).collect();
            return Err(args.invalid(&format!(
                "argument include has unknown value {value}; allowed: {}",
                allowed.join(", ")
            )));
        };
        if !out.contains(section) {
            out.push(*section);
        }
    }
    Ok(out)
}

/// One bounded section: how many entries the file holds, how many come back,
/// whether the list was cut and the items themselves (already cut to `limit`).
fn section(total: usize, items: Vec<Value>) -> Value {
    json!({
        "count": total,
        "returned": items.len(),
        "truncated": total > items.len(),
        "items": items,
    })
}

/// The id of a library entry: the stored `id`, falling back to the map key.
fn id_of(key: &str, item: &Value) -> Value {
    item.get("id").cloned().unwrap_or_else(|| json!(key))
}

/// One stored attribute of a library entry; a missing one is `null`.
fn stored(item: &Value, key: &str) -> Value {
    item.get(key).cloned().unwrap_or(Value::Null)
}

/// `data.colors`: id, name, path, color and opacity of every color.
fn color_section(file: &Value, limit: usize) -> Result<Value, PenpotterError> {
    let entries = files::library_entries(file, "colors")?;
    let total = entries.len();
    let items: Vec<Value> = entries
        .iter()
        .take(limit)
        .map(|(key, color)| {
            json!({
                "id": id_of(key, color),
                "name": stored(color, "name"),
                "path": stored(color, "path"),
                "color": stored(color, "color"),
                "opacity": stored(color, "opacity"),
            })
        })
        .collect();
    Ok(section(total, items))
}

/// `data.typographies`: id, name, path and the typography attributes every
/// typography carries (the same list the text detail projects).
fn typography_section(file: &Value, limit: usize) -> Result<Value, PenpotterError> {
    let entries = files::library_entries(file, "typographies")?;
    let total = entries.len();
    let items: Vec<Value> = entries
        .iter()
        .take(limit)
        .map(|(key, item)| {
            let mut projected = Map::new();
            projected.insert("id".to_string(), id_of(key, item));
            projected.insert("name".to_string(), stored(item, "name"));
            projected.insert("path".to_string(), stored(item, "path"));
            for attr in files::TYPOGRAPHY_KEYS {
                projected.insert(attr.to_string(), stored(item, attr));
            }
            Value::Object(projected)
        })
        .collect();
    Ok(section(total, items))
}

/// `data.components`: id, name and path of every component of the file.
fn component_section(file: &Value, limit: usize) -> Result<Value, PenpotterError> {
    let entries = files::library_entries(file, "components")?;
    let total = entries.len();
    let items: Vec<Value> = entries
        .iter()
        .take(limit)
        .map(|(key, item)| {
            json!({
                "id": id_of(key, item),
                "name": stored(item, "name"),
                "path": stored(item, "path"),
            })
        })
        .collect();
    Ok(section(total, items))
}

/// The token sets (`data.tokensLib`) as a bounded summary plus the token
/// status (`data.tokensStatus`); token values never leave the file.
fn token_section(file: &Value, limit: usize) -> Result<Value, PenpotterError> {
    let sets = files::token_sets(file)?;
    let total = sets.len();
    let items: Vec<Value> = sets
        .iter()
        .take(limit)
        .map(|set| json!({ "type": set.kind, "set": set.set, "count": set.tokens }))
        .collect();
    Ok(json!({
        "status": files::tokens_status(file)?,
        "sets": section(total, items),
    }))
}
