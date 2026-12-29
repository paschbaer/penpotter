//! Opt-in detail of one shape read: the text projection, fills and strokes and
//! the component-instance flags.
//!
//! A `penpot_get_shape` answer stays compact unless the caller names what else
//! it wants (`include`), so a read of a design file never floods the answer
//! with a whole text content tree. Every key an include adds is present in the
//! result — a shape without the data answers `null`, like a missing compact
//! key.

use serde_json::{json, Map, Value};

use crate::files::TYPOGRAPHY_KEYS;

/// Characters of text one projection answers before it cuts and flags the cut.
pub const TEXT_MAX_CHARS: usize = 2000;

/// One optional part of a shape read a caller can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeDetail {
    Text,
    Fills,
    Component,
}

/// Every include name, in the order the error message lists them.
pub const INCLUDE_NAMES: [&str; 3] = ["text", "fills", "component"];

/// The component-instance flags of a shape, as Penpot stores them.
const COMPONENT_KEYS: [&str; 5] = [
    "componentRoot",
    "componentId",
    "componentFile",
    "componentPath",
    "mainInstance",
];

/// Parses the `include` selector against the allowed names; an unknown name is
/// reported together with the list of what is allowed. Duplicates collapse.
pub fn parse_include(values: &[String]) -> Result<Vec<ShapeDetail>, String> {
    let mut out: Vec<ShapeDetail> = Vec::with_capacity(values.len());
    for value in values {
        let detail = match value.as_str() {
            "text" => ShapeDetail::Text,
            "fills" => ShapeDetail::Fills,
            "component" => ShapeDetail::Component,
            other => {
                return Err(format!(
                    "argument include has unknown value {other}; allowed: {}",
                    INCLUDE_NAMES.join(", ")
                ))
            }
        };
        if !out.contains(&detail) {
            out.push(detail);
        }
    }
    Ok(out)
}

/// The keys an include adds to a shape projection.
pub fn detail_fields(shape: &Value, wants: &[ShapeDetail]) -> Map<String, Value> {
    let mut out = Map::new();
    for want in wants {
        match want {
            ShapeDetail::Text => {
                out.insert("text".to_string(), text_detail(shape));
            }
            ShapeDetail::Fills => {
                out.insert("fills".to_string(), stored(shape, "fills"));
                out.insert("strokes".to_string(), stored(shape, "strokes"));
            }
            ShapeDetail::Component => {
                out.insert("component".to_string(), component_detail(shape));
            }
        }
    }
    out
}

/// One stored attribute of a shape; a missing one is `null`.
fn stored(shape: &Value, key: &str) -> Value {
    shape.get(key).cloned().unwrap_or(Value::Null)
}

/// The component-instance flags of a shape; every flag of a shape that is not
/// part of a component is `null`.
fn component_detail(shape: &Value) -> Value {
    let mut out = Map::new();
    for key in COMPONENT_KEYS {
        out.insert(key.to_string(), stored(shape, key));
    }
    Value::Object(out)
}

/// The bounded text projection of a shape: the paragraph texts joined by
/// newlines, the paragraph count and the typography of the first paragraph.
/// `null` for a shape without a content tree.
fn text_detail(shape: &Value) -> Value {
    let Some(content) = shape.get("content") else {
        return Value::Null;
    };
    let paragraphs = paragraph_nodes(content);
    if paragraphs.is_empty() {
        return Value::Null;
    }
    let mut text = String::new();
    let mut budget = TEXT_MAX_CHARS;
    let mut text_truncated = false;
    for (index, node) in paragraphs.iter().enumerate() {
        if index > 0 {
            text_truncated |= append_bounded(&mut text, "\n", &mut budget);
        }
        text_truncated |= collect_text(node, &mut text, &mut budget);
    }
    let mut out = Map::new();
    out.insert("text".to_string(), json!(text));
    out.insert("textTruncated".to_string(), json!(text_truncated));
    out.insert("paragraphs".to_string(), json!(paragraphs.len()));
    for key in TYPOGRAPHY_KEYS {
        out.insert(key.to_string(), stored(paragraphs[0], key));
    }
    Value::Object(out)
}

/// Every paragraph node of a Penpot content tree, in document order.
fn paragraph_nodes(content: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    collect_paragraphs(content, &mut out);
    out
}

fn collect_paragraphs<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    let Some(children) = node.get("children").and_then(Value::as_array) else {
        return;
    };
    for child in children {
        match child.get("type").and_then(Value::as_str) {
            Some("paragraph") => out.push(child),
            _ => collect_paragraphs(child, out),
        }
    }
}

/// Appends the `text` of every text node below `node`, in document order,
/// while the character budget lasts. Returns whether something was cut — the
/// text is never materialised beyond the budget.
fn collect_text(node: &Value, out: &mut String, budget: &mut usize) -> bool {
    let mut cut = false;
    if let Some(text) = node.get("text").and_then(Value::as_str) {
        cut |= append_bounded(out, text, budget);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            cut |= collect_text(child, out, budget);
        }
    }
    cut
}

/// Appends `text` to `out` while `budget` lasts and reports whether the text
/// was cut.
fn append_bounded(out: &mut String, text: &str, budget: &mut usize) -> bool {
    for ch in text.chars() {
        if *budget == 0 {
            return true;
        }
        out.push(ch);
        *budget -= 1;
    }
    false
}
