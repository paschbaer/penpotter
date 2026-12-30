//! Composite tool registry: every tool that is not a plain RPC — the semantic
//! shape tools, the library reader and the write packages — is a module that
//! exports `TOOL_NAMES` and `call`. This list is the one place a module is
//! registered; the dispatcher walks it instead of growing a branch per module,
//! and the module's `TOOL_NAMES` is the single source of its tool names.

use penpotter_core::PenpotterError;
use serde_json::Value;

use crate::config::PenpotConfig;
use crate::transport::PenpotHttp;
use crate::{
    attrs, library, media, pages, properties, shape_types, shapes, snapshot, structure, text,
};

/// One composite module: its tool names and the function that runs them.
pub struct CompositeModule {
    pub tools: &'static [&'static str],
    pub call: fn(&dyn PenpotHttp, &PenpotConfig, &str, &Value) -> Result<Value, PenpotterError>,
}

/// Every composite module, in catalog order.
pub const MODULES: [CompositeModule; 10] = [
    CompositeModule {
        tools: &shapes::TOOL_NAMES,
        call: shapes::call,
    },
    CompositeModule {
        tools: &library::TOOL_NAMES,
        call: library::call,
    },
    CompositeModule {
        tools: &text::TOOL_NAMES,
        call: text::call,
    },
    CompositeModule {
        tools: &pages::TOOL_NAMES,
        call: pages::call,
    },
    CompositeModule {
        tools: &shape_types::TOOL_NAMES,
        call: shape_types::call,
    },
    CompositeModule {
        tools: &properties::TOOL_NAMES,
        call: properties::call,
    },
    CompositeModule {
        tools: &structure::TOOL_NAMES,
        call: structure::call,
    },
    CompositeModule {
        tools: &snapshot::TOOL_NAMES,
        call: snapshot::call,
    },
    CompositeModule {
        tools: &attrs::TOOL_NAMES,
        call: attrs::call,
    },
    CompositeModule {
        tools: &media::TOOL_NAMES,
        call: media::call,
    },
];

/// The module that owns `name`, if any.
pub fn find(name: &str) -> Option<&'static CompositeModule> {
    MODULES.iter().find(|module| module.tools.contains(&name))
}

/// Whether `name` is a composite tool.
pub fn is_tool(name: &str) -> bool {
    find(name).is_some()
}

/// Every composite tool name, in registry order.
pub fn tool_names() -> Vec<&'static str> {
    MODULES
        .iter()
        .flat_map(|module| module.tools.iter().copied())
        .collect()
}
