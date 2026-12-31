//! Change-protocol probes: candidate `add-obj` maps and the candidate changes
//! for change/object types the tools do not cover yet. Scratch file only — an
//! accepted candidate bumps the file's revision.

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::change::{get_file, send_raw};
use crate::config::PenpotConfig;
use crate::files;
use crate::transport::PenpotHttp;

/// Candidate `add-obj` changes, from the smallest object map upwards. Every
/// identifier is a fresh random UUID — the page id included — so a candidate
/// reveals the object schema without naming anything real.
///
/// Warning: a page id that does not exist is no safety net. Against a live
/// instance (2026-12) the complete candidate answered HTTP 200 and bumped the
/// file revision, without leaving a visible shape behind. Only point this at
/// a scratch file.
fn add_obj_candidates() -> Result<Vec<(&'static str, Value)>, PenpotterError> {
    let page_id = files::new_uuid()?;
    let frame_id = files::new_uuid()?;
    let id = files::new_uuid()?;
    let selrect = json!({
        "x": 0, "y": 0, "width": 10, "height": 10,
        "x1": 0, "y1": 0, "x2": 10, "y2": 10
    });
    let points = json!([
        { "x": 0, "y": 0 }, { "x": 10, "y": 0 },
        { "x": 10, "y": 10 }, { "x": 0, "y": 10 }
    ]);
    let transform = json!({ "a": 1, "b": 0, "c": 0, "d": 1, "e": 0, "f": 0 });
    let mut out: Vec<(&'static str, Value)> = Vec::new();
    out.push((
        "minimal obj",
        files::add_obj(
            &id,
            &page_id,
            &frame_id,
            json!({ "id": id, "type": "rect", "name": "penpotter probe" }),
        ),
    ));
    out.push((
        "kebab keys, box only",
        files::add_obj(
            &id,
            &page_id,
            &frame_id,
            json!({
                "id": id, "type": "rect", "name": "penpotter probe",
                "frame-id": frame_id, "parent-id": frame_id,
                "x": 0, "y": 0, "width": 10, "height": 10,
            }),
        ),
    ));
    out.push((
        "kebab keys, full geometry",
        files::add_obj(
            &id,
            &page_id,
            &frame_id,
            json!({
                "id": id, "type": "rect", "name": "penpotter probe",
                "frame-id": frame_id, "parent-id": frame_id,
                "x": 0, "y": 0, "width": 10, "height": 10, "rotation": 0,
                "selrect": selrect, "points": points,
                "transform": transform, "transform-inverse": transform,
            }),
        ),
    ));
    out.push((
        "camel keys, full geometry",
        files::add_obj(
            &id,
            &page_id,
            &frame_id,
            json!({
                "id": id, "type": "rect", "name": "penpotter probe",
                "frameId": frame_id, "parentId": frame_id,
                "x": 0, "y": 0, "width": 10, "height": 10, "rotation": 0,
                "selrect": selrect, "points": points,
                "transform": transform, "transformInverse": transform,
            }),
        ),
    ));
    Ok(out)
}

/// Sends candidate `add-obj` changes to `update-file` and prints Penpot's
/// answer to each, so the change schema is learned from the instance instead
/// of guessed. The revision is the file's own. Use a scratch file only: an
/// accepted candidate bumps that file's revision (see `add_obj_candidates`).
pub fn probe_add_obj(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let file = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&file)?;
    let mut lines = vec![format!(
        "add-obj probe on file {} revn={} vern={}",
        revision.id, revision.revn, revision.vern
    )];
    for (label, change) in add_obj_candidates()? {
        let session_id = files::new_session_id()?;
        let body =
            files::update_file_body(file_id, &session_id, revision.revn, revision.vern, &[change]);
        match send_raw(http, config, "update-file", body) {
            Ok((status, answer)) => {
                let text: String = answer.to_string().chars().take(400).collect();
                lines.push(format!("{label} -> HTTP {status} {text}"));
            }
            Err(error) => lines.push(format!("{label} -> {}", error.text())),
        }
    }
    Ok(lines.join("\n"))
}

/// Candidate changes for the object types the tools do not cover yet — a
/// `path` object and a `group` object — sent one at a time against a fresh
/// revision, so Penpot's validation text names the schema a change needs.
/// Scratch file only: an accepted candidate changes the file.
///
/// `mov-objects` is not listed any more: it is covered by the tools and only
/// reparents in its Transit form (the JSON form is a silent no-op — see
/// `transit::mov_objects_change`).
pub fn probe_changes(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let labels = [
        "path object, empty content",
        "path object, string content",
        "group object, empty shapes",
    ];
    let mut lines = Vec::new();
    for label in labels {
        let file = get_file(http, config, file_id)?;
        let revision = files::parse_revision(&file)?;
        let Some(shape) = files::select_shape(&file)? else {
            return Err(PenpotterError::new(
                penpotter_core::ErrorCode::InvalidArguments,
                format!("file {file_id} carries no editable shape"),
                false,
            ));
        };
        let stored = files::find_shape_object(&file, &shape.id)?
            .cloned()
            .unwrap_or(Value::Null);
        let frame_id = stored
            .get("frameId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID)
            .to_string();
        let page_id = shape.page_id.clone();
        let session_id = files::new_session_id()?;
        let new_id = files::new_uuid()?;
        let geometry_object = |id: &str, kind: &str| -> Value {
            json!({
                "id": id, "type": kind, "name": format!("penpotter probe {kind}"),
                "pageId": page_id, "parentId": frame_id, "frameId": frame_id,
                "x": 10.0, "y": 10.0, "width": 40.0, "height": 30.0, "rotation": 0,
                "selrect": { "x": 10.0, "y": 10.0, "width": 40.0, "height": 30.0,
                             "x1": 10.0, "y1": 10.0, "x2": 50.0, "y2": 40.0 },
                "points": [ { "x": 10.0, "y": 10.0 }, { "x": 50.0, "y": 10.0 },
                            { "x": 50.0, "y": 40.0 }, { "x": 10.0, "y": 40.0 } ],
                "transform": { "a": 1, "b": 0, "c": 0, "d": 1, "e": 0, "f": 0 },
                "transformInverse": { "a": 1, "b": 0, "c": 0, "d": 1, "e": 0, "f": 0 }
            })
        };
        let changes: Vec<Value> = match label {
            "path object, empty content" => {
                let mut object = geometry_object(&new_id, "path");
                object["content"] = json!([]);
                vec![files::add_obj(&new_id, &page_id, &frame_id, object)]
            }
            "path object, string content" => {
                let mut object = geometry_object(&new_id, "path");
                object["content"] = json!("M 10 10 L 50 10 L 50 40 Z");
                vec![files::add_obj(&new_id, &page_id, &frame_id, object)]
            }
            _ => {
                let mut object = geometry_object(&new_id, "group");
                object["shapes"] = json!([]);
                vec![files::add_obj(&new_id, &page_id, &frame_id, object)]
            }
        };
        let body = files::update_file_body(
            file_id,
            &session_id,
            revision.revn,
            revision.vern,
            &changes,
        );
        let (status, answer) = send_raw(http, config, "update-file", body)?;
        let text: String = answer.to_string().chars().take(3000).collect();
        lines.push(format!("{label} -> HTTP {status} {text}"));
    }
    Ok(lines.join("\n"))
}
