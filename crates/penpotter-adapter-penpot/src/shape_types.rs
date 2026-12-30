//! Shape type creation tools: frame and ellipse objects on top of `add-obj`.
//!
//! Both are the live-proven rectangle object with another `type` — Penpot
//! stores a frame and an ellipse through the same box attributes — so the tools
//! share the placement, the change and the read-back and differ only in the
//! object map they build.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::geometry;
use crate::objects::{ellipse_object, frame_object, RectBox};
use crate::place;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 2] = ["penpot_create_frame", "penpot_create_ellipse"];

/// Whether `name` is one of this module's tools.
pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// The shape kind a call creates: the Penpot `type` and the tool that asks
/// for it.
#[derive(Clone, Copy)]
enum Kind {
    Frame,
    Ellipse,
}

impl Kind {
    fn tool(self) -> &'static str {
        match self {
            Kind::Frame => "penpot_create_frame",
            Kind::Ellipse => "penpot_create_ellipse",
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Kind::Frame => "frame",
            Kind::Ellipse => "ellipse",
        }
    }
}

/// Runs one shape type tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_create_frame" => create(http, config, args, Kind::Frame),
        "penpot_create_ellipse" => create(http, config, args, Kind::Ellipse),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a shape type tool"),
            false,
        )),
    }
}

/// Creates one shape of `kind` in a page frame (`add-obj`) and verifies the
/// stored object by reading the file back.
fn create(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
    kind: Kind,
) -> Result<Value, PenpotterError> {
    let args = Args::new(kind.tool(), args)?;
    args.allow(&[
        "fileId", "pageId", "frameId", "name", "x", "y", "width", "height",
    ])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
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
    let object = match kind {
        Kind::Frame => frame_object(&shape_id, &page_id, &frame_id, &name, rect, &[]),
        Kind::Ellipse => ellipse_object(&shape_id, &page_id, &frame_id, &name, rect),
    };
    let add = files::add_obj(&shape_id, &page_id, &frame_id, object);
    let back = edit::apply(http, config, &file_id, &revision, &[add])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| {
        object.get("type").and_then(Value::as_str) == Some(kind.kind())
            && geometry::geometry_matches(object, rect)
    });
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "frameId": frame_id,
        "name": name,
        "type": kind.kind(),
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
