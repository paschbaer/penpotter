//! Tool catalog and dispatch port.
//!
//! The catalog is the single source of truth for the `tools/list` surface; the
//! dispatcher is the port the protocol layer calls. The concrete dispatcher is
//! wired at the composition root and depends on nothing in this crate.

use serde_json::{json, Value};

use crate::error::{ErrorCode, PenpotterError};
use crate::progress::ProgressSink;

/// Validated view of a frozen tool catalog.
#[derive(Debug, Clone)]
pub struct ToolCatalog {
    tools: Vec<Value>,
}

impl ToolCatalog {
    /// Validates a parsed catalog: array of objects with a unique `name`,
    /// a `description` and an `inputSchema`. The projection keeps catalog order
    /// and exactly the three advertised fields.
    pub fn from_value(catalog: &Value) -> Result<Self, PenpotterError> {
        let arr = catalog.as_array().ok_or_else(|| {
            PenpotterError::new(
                ErrorCode::CatalogInvalid,
                "tool catalog must be an array of tool definitions",
                false,
            )
        })?;
        let mut tools = Vec::with_capacity(arr.len());
        let mut seen = std::collections::HashSet::new();
        for entry in arr {
            let name = entry["name"].as_str().ok_or_else(|| {
                PenpotterError::new(
                    ErrorCode::CatalogInvalid,
                    "tool definition without a name",
                    false,
                )
            })?;
            if !seen.insert(name.to_string()) {
                return Err(PenpotterError::new(
                    ErrorCode::CatalogInvalid,
                    format!("duplicate tool name {name} in the catalog"),
                    false,
                ));
            }
            if entry["description"].is_null() || entry["inputSchema"].is_null() {
                return Err(PenpotterError::new(
                    ErrorCode::CatalogInvalid,
                    format!("tool {name} is missing description or inputSchema"),
                    false,
                ));
            }
            tools.push(json!({
                "name": name,
                "description": entry["description"],
                "inputSchema": entry["inputSchema"],
            }));
        }
        Ok(Self { tools })
    }

    /// The `tools/list` projection (name, description, inputSchema, in order).
    pub fn tools_list_value(&self) -> Value {
        Value::Array(self.tools.clone())
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// Registered tool names in catalog order.
    pub fn names(&self) -> Vec<&str> {
        self.tools
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect()
    }

    /// The input schema of one tool, if registered.
    pub fn schema_for(&self, name: &str) -> Option<&Value> {
        self.tools
            .iter()
            .find(|t| t["name"] == name)
            .map(|t| &t["inputSchema"])
    }

    /// Whether the catalog advertises `name`.
    pub fn offers(&self, name: &str) -> bool {
        self.names().contains(&name)
    }

    /// The catalog serialized canonically (recursively key-sorted).
    pub fn surface_canonical_json(&self) -> String {
        canonicalize(&self.tools_list_value())
    }
}

/// Recursively key-sorts every object for byte-level comparison.
pub fn canonicalize(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner: Vec<String> = keys
                .into_iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(k).unwrap_or_else(|_| "\"\"".to_string()),
                        canonicalize(&map[k])
                    )
                })
                .collect();
            format!("{{{}}}", inner.join(","))
        }
        Value::Array(arr) => {
            let inner: Vec<String> = arr.iter().map(canonicalize).collect();
            format!("[{}]", inner.join(","))
        }
        other => other.to_string(),
    }
}

/// The dispatch port: executes ONE tool call and returns the MCP tool-result
/// value (`content`, `isError`). Implementations own their runtime and I/O.
pub trait ToolDispatcher: Send + Sync {
    fn call(&self, name: &str, args: &Value, meta: &Value, sink: Option<ProgressSink>) -> Value;
}

