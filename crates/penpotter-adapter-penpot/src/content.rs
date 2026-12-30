//! Penpot text content trees: the pure half of the text write tools.
//!
//! A text shape keeps its text in a `content` tree — a root node, a
//! paragraph-set, one paragraph per line and a text node below each
//! paragraph. The paragraph nodes carry the typography (`files::TYPOGRAPHY_KEYS`),
//! the same keys the shape detail reads; Penpot stores their values as strings.
//!
//! Nothing here does I/O: building, reading and rewriting a tree is plain data
//! work, so the tools and the tests share one model.

use penpotter_core::PenpotterError;
use serde_json::{json, Map, Value};

use crate::files;

/// Default typography of a new paragraph, in the order of `TYPOGRAPHY_KEYS`.
pub const DEFAULT_TYPOGRAPHY: [(&str, &str); 10] = [
    ("fontFamily", "sourcesanspro"),
    ("fontId", "sourcesanspro"),
    ("fontSize", "14"),
    ("fontWeight", "400"),
    ("fontStyle", "normal"),
    ("lineHeight", "1.2"),
    ("letterSpacing", "0"),
    ("textAlign", "left"),
    ("textTransform", "none"),
    ("textDecoration", "none"),
];

/// Every paragraph node of a content tree, in document order.
pub fn paragraphs(content: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    collect_paragraphs(content, &mut out);
    out
}

fn collect_paragraphs<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    let Some(children) = node.get("children").and_then(Value::as_array) else {
        return;
    };
    for child in children {
        let is_paragraph = child.get("type").and_then(Value::as_str) == Some("paragraph");
        if is_paragraph {
            out.push(child);
        } else {
            collect_paragraphs(child, out);
        }
    }
}

/// Every paragraph node of a content tree, mutable, in document order.
pub fn paragraphs_mut(content: &mut Value) -> Vec<&mut Value> {
    let mut out = Vec::new();
    collect_paragraphs_mut(content, &mut out);
    out
}

fn collect_paragraphs_mut<'a>(node: &'a mut Value, out: &mut Vec<&'a mut Value>) {
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    for child in children.iter_mut() {
        let is_paragraph = child.get("type").and_then(Value::as_str) == Some("paragraph");
        if is_paragraph {
            out.push(child);
        } else {
            collect_paragraphs_mut(child, out);
        }
    }
}

/// The plain text of a content tree: the text of every text node below each
/// paragraph, the paragraphs joined by a newline. `None` for a value that has
/// no paragraph at all.
pub fn plain_text(content: &Value) -> Option<String> {
    let paragraphs = paragraphs(content);
    if paragraphs.is_empty() {
        return None;
    }
    let lines: Vec<String> = paragraphs
        .iter()
        .map(|paragraph| {
            let mut text = String::new();
            collect_text(paragraph, &mut text);
            text
        })
        .collect();
    Some(lines.join("\n"))
}

fn collect_text(node: &Value, out: &mut String) {
    if let Some(text) = node.get("text").and_then(Value::as_str) {
        out.push_str(text);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            collect_text(child, out);
        }
    }
}

/// The default typography as `(key, value)` pairs.
pub fn default_typography() -> Vec<(String, String)> {
    DEFAULT_TYPOGRAPHY
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

/// The typography of one paragraph node, every key of `DEFAULT_TYPOGRAPHY`
/// present: a key the paragraph does not carry keeps its default.
fn typography_of(paragraph: &Value) -> Vec<(String, String)> {
    let mut out = default_typography();
    for (key, slot) in out.iter_mut() {
        if let Some(value) = paragraph.get(key.as_str()).and_then(Value::as_str) {
            *slot = value.to_string();
        }
    }
    out
}

/// The typography of every paragraph of a content tree, in document order;
/// empty for a value without a paragraph.
pub fn paragraph_typographies(content: &Value) -> Vec<Vec<(String, String)>> {
    paragraphs(content)
        .iter()
        .map(|paragraph| typography_of(paragraph))
        .collect()
}

/// Writes `typography` onto every paragraph node of `content` and answers how
/// many paragraphs were touched. A value without a content tree stays
/// unchanged.
pub fn set_typography(content: &mut Value, typography: &[(String, String)]) -> usize {
    let mut touched = 0usize;
    for paragraph in paragraphs_mut(content) {
        let Some(map) = paragraph.as_object_mut() else {
            continue;
        };
        for (key, value) in typography {
            map.insert(key.clone(), Value::String(value.clone()));
        }
        touched += 1;
    }
    touched
}

/// Builds a content tree for `text`: one paragraph per line; line `index`
/// carries the `index`-th typography of `typographies`, and a line beyond the
/// list carries the last one (the default typography when the list is empty).
/// Every node gets a fresh UUID.
pub fn content_tree(
    text: &str,
    typographies: &[Vec<(String, String)>],
) -> Result<Value, PenpotterError> {
    let fallback = typographies
        .last()
        .cloned()
        .unwrap_or_else(default_typography);
    let mut paragraph_nodes = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        let typography = typographies.get(index).unwrap_or(&fallback);
        let mut paragraph = Map::new();
        paragraph.insert("id".to_string(), json!(files::new_uuid()?));
        paragraph.insert("type".to_string(), json!("paragraph"));
        for (key, value) in typography {
            paragraph.insert(key.clone(), json!(value));
        }
        paragraph.insert(
            "children".to_string(),
            json!([{ "id": files::new_uuid()?, "type": "text", "text": line }]),
        );
        paragraph_nodes.push(Value::Object(paragraph));
    }
    Ok(json!({
        "id": files::new_uuid()?,
        "type": "root",
        "children": [{
            "id": files::new_uuid()?,
            "type": "paragraph-set",
            "children": paragraph_nodes,
        }]
    }))
}
