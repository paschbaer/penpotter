//! Diagnostic projections of a `get-file` answer: typed key inventories and
//! structure summaries used by the spike to diagnose an unexpected answer
//! shape without dumping the file. Pure functions, no I/O.

use serde_json::Value;

use crate::files::{page_entries, page_objects};

/// Attribute inventory of the first shape of each requested type: which keys
/// a shape of that type carries, with their JSON types. Used to learn the
/// object schema an `add-obj` change has to supply, without dumping shapes.
pub fn shape_keys_lines(file: &Value, kinds: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    let Ok(entries) = page_entries(file) else {
        return lines;
    };
    for kind in kinds {
        let found = entries.iter().find_map(|(page_id, page)| {
            page_objects(page)
                .into_iter()
                .find(|(id, shape)| {
                    id != page_id && shape.get("type").and_then(Value::as_str) == Some(*kind)
                })
                .map(|(id, shape)| (page_id.clone(), id, shape))
        });
        match found {
            Some((page_id, id, shape)) => lines.push(format!(
                "  {kind} {id} on page {page_id}: {}",
                keys_line(shape, 80)
            )),
            None => lines.push(format!("  {kind}: no such shape in this file")),
        }
    }
    lines
}

/// Typed key inventory of a JSON object, e.g.
/// `id:string name:string revn:number data:object pages:array(3)` — used to
/// diagnose an unexpected `get-file` answer shape without dumping the body.
fn describe_object(value: &Value) -> String {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, item)| format!("{key}:{}", describe_type(item)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => describe_type(value),
    }
}

fn describe_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "bool".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(_) => "string".to_string(),
        Value::Array(list) => format!("array({})", list.len()),
        Value::Object(map) => format!("object({})", map.len()),
    }
}

/// Diagnostic lines for an unexpected `get-file` answer: the typed key
/// inventory of the top level, of `data`, and of the first page (if any).
pub fn describe_file(file: &Value) -> Vec<String> {
    let mut out = vec![format!("  top-level: {}", describe_object(file))];
    let Some(data) = file.get("data") else {
        return out;
    };
    out.push(format!("  data: {}", describe_object(data)));
    if let Some(first) = data
        .get("pages")
        .and_then(Value::as_array)
        .and_then(|list| list.first())
    {
        out.push(format!("  data.pages[0]: {}", describe_object(first)));
    }
    if let Some(first) = data
        .get("pages-index")
        .and_then(Value::as_object)
        .and_then(|map| map.values().next())
    {
        out.push(format!("  data.pages-index[*]: {}", describe_object(first)));
    }
    out
}

/// Short type summary of a JSON value (`object(4)`, `array(5)`, `string(36)`).
pub fn describe(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "bool".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(text) => format!("string({})", text.chars().count()),
        Value::Array(items) => format!("array({})", items.len()),
        Value::Object(map) => format!("object({})", map.len()),
    }
}

/// `key:type` list of an object (or of an array's first items), bounded.
pub fn keys_line(value: &Value, limit: usize) -> String {
    match value {
        Value::Object(map) => map
            .iter()
            .take(limit)
            .map(|(key, item)| format!("{key}:{}", describe(item)))
            .collect::<Vec<_>>()
            .join(" "),
        Value::Array(items) => items
            .iter()
            .take(limit)
            .map(describe)
            .collect::<Vec<_>>()
            .join(" "),
        other => describe(other),
    }
}

/// Structure inventory of a `get-file` answer: which keys exist, of which
/// type, and where the pages and their objects actually live. Used when a
/// deployment's answer shape differs from the one the parser expects.
pub fn inspect_lines(file: &Value) -> Vec<String> {
    let mut lines = vec![format!("top-level: {}", keys_line(file, 40))];
    let Some(data) = file.get("data") else {
        lines.push("no `data` object".to_string());
        return lines;
    };
    lines.push(format!("data: {}", keys_line(data, 40)));
    if let Some(map) = data.as_object() {
        for (key, value) in map {
            match value {
                Value::Array(items) => {
                    let first = items
                        .first()
                        .map(describe)
                        .unwrap_or_else(|| "empty".to_string());
                    let preview = items
                        .first()
                        .filter(|item| item.is_string())
                        .and_then(Value::as_str)
                        .map(|text| format!(" = {text:?}"))
                        .unwrap_or_default();
                    lines.push(format!(
                        "data.{key}: {} first={first}{preview}",
                        describe(value)
                    ));
                    if let Some(Value::Object(first_map)) = items.first() {
                        lines.push(format!(
                            "  data.{key}[0]: {}",
                            keys_line(&Value::Object(first_map.clone()), 40)
                        ));
                    }
                }
                Value::Object(inner) => {
                    lines.push(format!("data.{key}: {}", describe(value)));
                    if let Some((first_key, first_value)) = inner.iter().next() {
                        lines.push(format!(
                            "  first key={first_key} value: {}",
                            keys_line(first_value, 40)
                        ));
                    }
                }
                other => lines.push(format!("data.{key}: {}", describe(other))),
            }
        }
    }
    lines
}
