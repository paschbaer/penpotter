//! Frozen-catalog tool registration: the complete tool surface is served from
//! the FROZEN catalog at `test-fixtures/tool-catalog.json`. The catalog file
//! and the embedded copy are compared byte-wise by the catalog drift test.

use std::path::Path;

use penpotter_core::{ErrorCode, PenpotterError, ToolCatalog};

/// Embedded copy of the frozen catalog (single source of truth for the
/// `tools/list` surface).
pub const CATALOG_JSON: &str = include_str!("../../../test-fixtures/tool-catalog.json");

/// The registered tool surface, in catalog order.
pub type ToolRegistry = ToolCatalog;

/// Builds the registry from the embedded frozen catalog.
pub fn embedded() -> ToolRegistry {
    let catalog: serde_json::Value =
        serde_json::from_str(CATALOG_JSON).expect("embedded frozen tool catalog parses");
    ToolRegistry::from_value(&catalog).expect("embedded frozen tool catalog is well-formed")
}

/// Builds the registry from a catalog file on disk (runtime override).
pub fn from_catalog_path(path: &Path) -> Result<ToolRegistry, PenpotterError> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        PenpotterError::new(
            ErrorCode::CatalogNotFound,
            format!("tool catalog unreadable ({}): {e}", path.display()),
            false,
        )
    })?;
    let catalog: serde_json::Value = serde_json::from_str(&raw).map_err(|e| {
        PenpotterError::new(
            ErrorCode::CatalogInvalid,
            format!("tool catalog invalid: {e}"),
            false,
        )
    })?;
    ToolRegistry::from_value(&catalog)
}
