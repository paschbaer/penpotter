//! Shape type creation tools: frame and ellipse objects on top of `add-obj`.
//!
//! Both are the live-proven rectangle object with another `type` — Penpot
//! stores a frame and an ellipse (shape type `circle`) through the same box
//! attributes — so the tools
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
use crate::objects::{ellipse_object, frame_object, group_object, path_object, RectBox};
use crate::place;
use crate::structure;
use crate::transit;
use crate::transport::PenpotHttp;

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 4] = [
    "penpot_create_frame",
    "penpot_create_ellipse",
    "penpot_create_path",
    "penpot_create_group",
];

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
            // Penpot's shape type for an ellipse is `circle`.
            Kind::Ellipse => "circle",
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
        "penpot_create_path" => create_path(http, config, args),
        "penpot_create_group" => create_group(http, config, args),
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

/// Creates one path shape: `add-obj` with the path content string, in the box
/// the caller names (the bounding box of the path). Penpot parses the string
/// and stores its normalized form, so the read-back checks the type, the box
/// and a non-empty stored content.
fn create_path(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_path", args)?;
    args.allow(&[
        "fileId", "pageId", "frameId", "name", "path", "x", "y", "width", "height",
    ])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
    let path = args.required_string("path")?;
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
    let object = path_object(&shape_id, &page_id, &frame_id, &name, rect, &path);
    let add = files::add_obj(&shape_id, &page_id, &frame_id, object);
    let back = edit::apply(http, config, &file_id, &revision, &[add])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| {
        object.get("type").and_then(Value::as_str) == Some("path")
            && geometry::geometry_matches(object, rect)
            && object
                .get("content")
                .and_then(Value::as_str)
                .is_some_and(|content| !content.trim().is_empty())
    });
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "frameId": frame_id,
        "name": name,
        "type": "path",
        "content": path,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}

/// The stored bounding box of a shape: its `selrect` when it carries one, the
/// plain box otherwise.
fn bounds_of(object: &Value) -> Option<RectBox> {
    let selrect = object.get("selrect");
    let read = |key: &str| selrect.and_then(|value| value.get(key)).and_then(Value::as_f64);
    if let (Some(x), Some(y), Some(width), Some(height)) =
        (read("x"), read("y"), read("width"), read("height"))
    {
        return Some(RectBox { x, y, width, height });
    }
    geometry::shape_box(object)
}

/// Creates a group around two or more shapes of one parent: one `add-obj`
/// adds the group (its box is the union of the children's boxes), the children
/// get the group as their `parentId` (with the parent's `frameId`), the group
/// lists them in `shapes` and the old parent's list loses them. The stored
/// group and the children's new parent are verified by reading the file back.
fn create_group(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_group", args)?;
    args.allow(&["fileId", "name", "shapeIds"])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
    let Some(shape_ids) = args.optional_string_list("shapeIds")? else {
        return Err(args.invalid("shapeIds needs at least two shapes to group"));
    };
    if shape_ids.len() < 2 {
        return Err(args.invalid("shapeIds needs at least two shapes to group"));
    }

    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let mut parent_id: Option<String> = None;
    let mut page_id: Option<String> = None;
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for id in &shape_ids {
        let Some(shape) = files::find_shape(&before, id)? else {
            return Err(args.invalid(&format!(
                "shape {id} is not in file {}",
                revision.id
            )));
        };
        place::refuse_root_frame(&args, &before, &shape)?;
        let Some(object) = files::find_shape_object(&before, id)? else {
            return Err(args.invalid(&format!("shape {id} has no object map")));
        };
        let parent = object
            .get("parentId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID)
            .to_string();
        match &parent_id {
            None => parent_id = Some(parent),
            Some(expected) if expected == &parent => {}
            Some(_) => return Err(args.invalid("shapeIds must share one parent")),
        }
        match &page_id {
            None => page_id = Some(shape.page_id.clone()),
            Some(expected) if expected == &shape.page_id => {}
            Some(_) => return Err(args.invalid("shapeIds must be on one page")),
        }
        let box_ = bounds_of(object)
            .ok_or_else(|| args.invalid(&format!("shape {id} carries no box")))?;
        min_x = min_x.min(box_.x);
        min_y = min_y.min(box_.y);
        max_x = max_x.max(box_.x + box_.width);
        max_y = max_y.max(box_.y + box_.height);
    }
    let parent_id = parent_id.unwrap_or_else(|| files::NIL_FRAME_ID.to_string());
    let page_id = page_id.unwrap_or_default();
    let rect = RectBox {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    };
    let group_id = files::new_uuid()?;
    let parent_frame = structure::parent_frame(&before, &parent_id)?;
    // The group is added flat into the frame (Penpot registers it there) and
    // reparented under `parent_id` when that parent is a group of its own.
    let mut group = group_object(&group_id, &page_id, &parent_frame, &name, rect);
    group["parentId"] = json!(parent_id);
    let add = files::add_obj(&group_id, &page_id, &parent_frame, group);
    let after_add = edit::apply(http, config, &file_id, &revision, &[add])?;
    // The reparenting writes id-valued attributes (`parent-id`, `frame-id`,
    // the `shapes` list): Penpot validates them as UUIDs, so the change goes
    // out as Transit with `~u` codes — a JSON string is not a UUID there.
    let mut changes = Vec::new();
    for id in &shape_ids {
        changes.push(transit::mod_obj_set_transit(
            &page_id,
            id,
            &[
                ("parent-id", transit::uuid(&group_id)),
                ("frame-id", transit::uuid(&parent_frame)),
            ],
        ));
    }
    changes.push(transit::mod_obj_set_transit(
        &page_id,
        &group_id,
        &[("shapes", transit::uuid_list(&shape_ids))],
    ));
    if parent_id == parent_frame {
        // add-obj appended the group to the parent's list: the children leave it.
        if let Some(old_parent) = files::find_shape_object(&after_add.file, &parent_id)? {
            let mut list = structure::child_ids(old_parent);
            list.retain(|child| !shape_ids.contains(child));
            changes.push(transit::mod_obj_set_transit(
                &page_id,
                &parent_id,
                &[("shapes", transit::uuid_list(&list))],
            ));
        }
    } else {
        // add-obj registered the group in the frame: the frame returns to its
        // earlier children and the parent group lists the new group instead of
        // the children.
        changes.push(transit::mod_obj_set_transit(
            &page_id,
            &group_id,
            &[("parent-id", transit::uuid(&parent_id))],
        ));
        let frame_children = files::find_shape_object(&before, &parent_frame)?
            .map(structure::child_ids)
            .unwrap_or_default();
        changes.push(transit::mod_obj_set_transit(
            &page_id,
            &parent_frame,
            &[("shapes", transit::uuid_list(&frame_children))],
        ));
        let mut list = files::find_shape_object(&before, &parent_id)?
            .map(structure::child_ids)
            .unwrap_or_default();
        list.retain(|child| !shape_ids.contains(child));
        list.push(group_id.clone());
        changes.push(transit::mod_obj_set_transit(
            &page_id,
            &parent_id,
            &[("shapes", transit::uuid_list(&list))],
        ));
    }
    let back = edit::apply_transit(http, config, &file_id, &after_add.revision, &changes)?;

    let stored_group = files::find_shape_object(&back.file, &group_id)?;
    let group_ok = stored_group.is_some_and(|object| {
        object.get("type").and_then(Value::as_str) == Some("group")
            && object
                .get("shapes")
                .and_then(Value::as_array)
                .is_some_and(|list| list.len() == shape_ids.len())
    });
    let mut moved = 0usize;
    for id in &shape_ids {
        let parent = files::find_shape_object(&back.file, id)?
            .and_then(|object| object.get("parentId"))
            .and_then(Value::as_str)
            .map(str::to_string);
        if parent.as_deref() == Some(group_id.as_str()) {
            moved += 1;
        }
    }
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": group_id,
        "pageId": page_id,
        "parentId": parent_id,
        "name": name,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "groupedShapes": shape_ids.len(),
        "verified": group_ok && moved == shape_ids.len(),
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
