//! Text write tools: the content tree of a text shape.
//!
//! Penpot keeps the text of a text shape in its `content` attribute — a
//! paragraph per line with the typography on the paragraph nodes. Writing the
//! text therefore means rewriting that tree; changing the typography means
//! rewriting the paragraph nodes of the existing tree. Both tools read the
//! file, send one `mod-obj` change and report what the read-back shows.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Map, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::content;
use crate::edit;
use crate::files::{self, TYPOGRAPHY_KEYS};
use crate::objects::{rect_object, RectBox};
use crate::place;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 3] = [
    "penpot_set_shape_text",
    "penpot_create_text",
    "penpot_set_shape_typography",
];

/// Runs one text tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_set_shape_text" => set_shape_text(http, config, args),
        "penpot_create_text" => create_text(http, config, args),
        "penpot_set_shape_typography" => set_shape_typography(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a text tool"),
            false,
        )),
    }
}

/// The stored text shape of a file: its reference and its object map. Any
/// other shape kind is refused before a change is built.
fn stored_text_shape(
    args: &Args,
    file: &Value,
    file_id: &str,
    shape_id: &str,
) -> Result<(files::ShapeRef, Value), PenpotterError> {
    let Some(shape) = files::find_shape(file, shape_id)? else {
        return Err(args.invalid(&format!(
            "shape {shape_id} is not in file {file_id}"
        )));
    };
    if shape.kind != "text" {
        return Err(args.invalid(&format!(
            "shape {shape_id} is a {}, not a text shape",
            shape.kind
        )));
    }
    let Some(object) = files::find_shape_object(file, shape_id)? else {
        return Err(args.invalid(&format!("shape {shape_id} has no object map")));
    };
    Ok((shape, object.clone()))
}

/// Replaces the text of a text shape (`mod-obj` set `content`): one paragraph
/// per line, the existing typography of the shape carried over.
fn set_shape_text(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_text", args)?;
    args.allow(&["fileId", "shapeId", "text"])?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let text = args.required_text("text")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (shape, object) = stored_text_shape(&args, &before, &revision.id, &shape_id)?;
    let typographies = match object.get("content") {
        Some(content_value) => {
            let carried = content::paragraph_typographies(content_value);
            if carried.is_empty() {
                vec![content::default_typography()]
            } else {
                carried
            }
        }
        None => vec![content::default_typography()],
    };
    let tree = content::content_tree(&text, &typographies)?;
    let paragraphs = content::paragraphs(&tree).len();
    let edit = files::mod_obj_set(&shape.page_id, &shape_id, "content", tree);
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?
        .and_then(|object| object.get("content"))
        .and_then(content::plain_text);
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "text": text,
        "paragraphs": paragraphs,
        "verified": stored.as_deref() == Some(text.as_str()),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Creates a text shape (`add-obj`): a text object with a fresh content tree
/// and the default typography, placed like a rectangle.
fn create_text(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_text", args)?;
    args.allow(&[
        "fileId", "pageId", "frameId", "name", "text", "x", "y", "width", "height",
    ])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
    let text = args.required_text("text")?;
    let rect = RectBox {
        x: args.required_number("x")?,
        y: args.required_number("y")?,
        width: args.required_number("width")?,
        height: args.required_number("height")?,
    };
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Err(args.invalid("width and height must be greater than zero"));
    }
    let page_wanted = args.optional_string("pageId")?;
    let frame_wanted = args.optional_string("frameId")?;

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (page_id, frame_id) = place::target_frame(
        &before,
        &revision.id,
        page_wanted.as_deref(),
        frame_wanted.as_deref(),
        &args,
    )?;
    let shape_id = files::new_uuid()?;
    let mut object = rect_object(&shape_id, &page_id, &frame_id, &name, rect);
    object["type"] = json!("text");
    object["growType"] = json!("fixed");
    object["content"] = content::content_tree(&text, &[content::default_typography()])?;
    let add = files::add_obj(&shape_id, &page_id, &frame_id, object);
    let back = edit::apply(http, config, &file_id, &revision, &[add])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?
        .and_then(|object| object.get("content"))
        .and_then(content::plain_text);
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "frameId": frame_id,
        "name": name,
        "text": text,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": stored.as_deref() == Some(text.as_str()),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// Writes typography keys onto every paragraph of a text shape (`mod-obj` set
/// `content`), leaving the text and the untouched keys alone.
fn set_shape_typography(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_set_shape_typography", args)?;
    let mut allowed: Vec<&str> = vec!["fileId", "shapeId"];
    allowed.extend(TYPOGRAPHY_KEYS);
    args.allow(&allowed)?;
    let file_id = args.required_string("fileId")?;
    let shape_id = args.required_string("shapeId")?;
    let mut requested: Vec<(String, String)> = Vec::new();
    for key in TYPOGRAPHY_KEYS {
        if let Some(value) = args.optional_string(key)? {
            requested.push((key.to_string(), value));
        }
    }
    if requested.is_empty() {
        return Err(args.invalid(&format!(
            "at least one typography argument is required: {}",
            TYPOGRAPHY_KEYS.join(", ")
        )));
    }

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (shape, object) = stored_text_shape(&args, &before, &revision.id, &shape_id)?;
    let Some(mut tree) = object.get("content").cloned() else {
        return Err(args.invalid(&format!(
            "shape {shape_id} has no content tree to change"
        )));
    };
    if content::set_typography(&mut tree, &requested) == 0 {
        return Err(args.invalid(&format!(
            "shape {shape_id} has no paragraph to change"
        )));
    }
    let edit = files::mod_obj_set(&shape.page_id, &shape_id, "content", tree);
    let back = edit::apply(http, config, &file_id, &revision, &[edit])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?
        .and_then(|object| object.get("content"))
        .cloned();
    let verified = stored.as_ref().is_some_and(|tree| {
        let paragraphs = content::paragraphs(tree);
        !paragraphs.is_empty()
            && paragraphs.iter().all(|paragraph| {
                requested.iter().all(|(key, value)| {
                    paragraph.get(key.as_str()).and_then(Value::as_str) == Some(value.as_str())
                })
            })
    });
    let typography: Map<String, Value> = requested
        .iter()
        .map(|(key, value)| (key.clone(), json!(value)))
        .collect();
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": shape.page_id,
        "typography": Value::Object(typography),
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
