//! Registry/catalog guard: the composite registry and the frozen catalog name
//! the same tools — every registry tool is advertised exactly once, every
//! non-RPC catalog entry is owned by a registry module, and no module name
//! appears twice.

mod support;

use penpotter_adapter_penpot::registry;
use penpotter_adapter_penpot::rpc::PenpotCommand;
use serde_json::Value;

fn catalog() -> Vec<Value> {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-fixtures/tool-catalog.json"
    ))
    .expect("catalog fixture readable");
    let parsed: Value = serde_json::from_str(&raw).expect("catalog fixture is json");
    parsed.as_array().expect("catalog is an array").clone()
}

#[test]
fn every_registry_tool_is_advertised_once_and_no_unknown_tool_is_listed() {
    let catalog = catalog();
    let names: Vec<String> = catalog
        .iter()
        .map(|entry| entry["name"].as_str().expect("tool name").to_string())
        .collect();

    for tool in registry::tool_names() {
        let count = names.iter().filter(|name| name.as_str() == tool).count();
        assert_eq!(count, 1, "registry tool {tool} is advertised {count} times");
    }
    for name in &names {
        let known = name == "penpotter_info"
            || PenpotCommand::from_tool_name(name).is_some()
            || registry::is_tool(name);
        assert!(known, "catalog advertises {name} without an owner");
    }
}

#[test]
fn the_registry_names_every_tool_exactly_once() {
    let names = registry::tool_names();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    let before = sorted.len();
    sorted.dedup();
    assert_eq!(before, sorted.len(), "a tool is registered twice: {names:?}");
    for tool in &names {
        assert!(registry::is_tool(tool), "{tool} is not routed");
        assert!(registry::find(tool).is_some(), "{tool} has no module");
    }
    assert!(!registry::is_tool("not-a-tool"));
    assert!(registry::find("not-a-tool").is_none());
}
