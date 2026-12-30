//! Shape object maps for `add-obj`: the box of a shape and the object
//! builders the change protocol sends. Pure data, no I/O.

use serde_json::{json, Value};

/// The box of a rectangle: position and size in the parent frame's space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A rectangle object map for `add-obj`, in the camelCase form `get-file`
/// answers. Carries the geometry Penpot's malli schema requires: the box plus
/// `selrect`, the four corner `points` and the identity `transform`.
pub fn rect_object(
    id: &str,
    page_id: &str,
    frame_id: &str,
    name: &str,
    rect: RectBox,
) -> Value {
    let RectBox { x, y, width, height } = rect;
    let transform = json!({ "a": 1, "b": 0, "c": 0, "d": 1, "e": 0, "f": 0 });
    json!({
        "id": id,
        "type": "rect",
        "name": name,
        "pageId": page_id,
        "frameId": frame_id,
        "parentId": frame_id,
        "x": x,
        "y": y,
        "width": width,
        "height": height,
        "rotation": 0,
        "selrect": {
            "x": x, "y": y, "width": width, "height": height,
            "x1": x, "y1": y, "x2": x + width, "y2": y + height
        },
        "points": [
            { "x": x, "y": y },
            { "x": x + width, "y": y },
            { "x": x + width, "y": y + height },
            { "x": x, "y": y + height }
        ],
        "transform": transform,
        "transformInverse": transform,
    })
}

/// An ellipse object map for `add-obj`: the rectangle object with Penpot's
/// shape type `circle`. Penpot's shape schema names the ellipse type
/// `circle` — an object with `type: ellipse` is refused with
/// `params-validation`, the schema has no such branch (checked live against
/// the deployment) — and it stores the shape through the same box attributes
/// as a rectangle.
pub fn ellipse_object(
    id: &str,
    page_id: &str,
    frame_id: &str,
    name: &str,
    rect: RectBox,
) -> Value {
    let mut object = rect_object(id, page_id, frame_id, name, rect);
    object["type"] = json!("circle");
    object
}

/// A frame object map for `add-obj`: the rectangle object with type `frame`
/// and the listed children, used by the frame tools and the delete probe.
pub fn frame_object(
    id: &str,
    page_id: &str,
    root_frame_id: &str,
    name: &str,
    rect: RectBox,
    children: &[&str],
) -> Value {
    let mut object = rect_object(id, page_id, root_frame_id, name, rect);
    object["type"] = json!("frame");
    object["shapes"] = json!(children);
    object
}
