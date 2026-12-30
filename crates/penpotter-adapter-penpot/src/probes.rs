//! Probe modes and live diagnostics of the spike: side-effect-free calls and
//! experiments that learn how a deployment answers — which path prefix serves,
//! which parameters an RPC requires, which change fields Penpot validates and
//! which Transit record tags its reader understands. They print Penpot's own
//! validation text instead of guessing, and none of them is part of the tool
//! surface.

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::body;
use crate::change::{get_file, send_raw};
use crate::config::PenpotConfig;
use crate::files;
use crate::geometry;
use crate::objects;
use crate::rpc::PenpotCommand;
use crate::transport::{BodyEncoding, PenpotHttp, PenpotRequest};

/// Diagnostic: one `mod-obj` change with a `set` per attribute, then the file
/// read back with the stored shape verbatim — lets a rejected change be
/// bisected attribute by attribute.
pub fn set_attr(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    shape_id: &str,
    pairs: &[(String, Value)],
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = files::find_shape(&before, shape_id)?.ok_or_else(|| {
        PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )
    })?;
    let operations: Vec<Value> = pairs
        .iter()
        .map(|(attr, val)| json!({ "type": "set", "attr": attr, "val": val }))
        .collect();
    let change = geometry::mod_obj_set_many(&shape.page_id, shape_id, operations);
    let session_id = files::new_session_id()?;
    let body = files::update_file_body(
        file_id,
        &session_id,
        revision.revn,
        revision.vern,
        &[change],
    );
    let (status, answer) = send_raw(http, config, "update-file", body)?;
    let text: String = answer.to_string().chars().take(1500).collect();
    lines.push(format!("update-file -> HTTP {status} {text}"));
    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    lines.push(format!(
        "file after: revn={} vern={}",
        after_revision.revn, after_revision.vern
    ));
    if let Some(stored) = files::find_shape_object(&after, shape_id)? {
        lines.push(format!("shape: {stored}"));
    }
    Ok(lines.join("\n"))
}

/// Sends one Transit-encoded geometry change with explicit record tags and
/// prints Penpot's answer verbatim, then the stored shape — the bisect step
/// that names the record tags a deployment's Transit reader understands.
pub fn transit_probe(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    shape_id: &str,
    rect_tag: &str,
    point_tag: &str,
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = files::find_shape(&before, shape_id)?.ok_or_else(|| {
        PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )
    })?;
    let stored = files::find_shape_object(&before, shape_id)?.ok_or_else(|| {
        PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )
    })?;
    let Some(current) = geometry::shape_box(stored) else {
        return Err(PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} carries no numeric box"),
            false,
        ));
    };
    let rect = objects::RectBox {
        x: current.x + 10.0,
        ..current
    };
    let change = geometry::transit_geometry_change_with(
        &shape.page_id, shape_id, rect, rect_tag, point_tag,
    );
    let session_id = files::new_session_id()?;
    let body = crate::transit::update_file_body(
        file_id,
        &session_id,
        revision.revn,
        revision.vern,
        &[change],
    );
    let (status, answer) = crate::change::send_raw_transit(http, config, "update-file", body)?;
    let text: String = answer.to_string().chars().take(2500).collect();
    lines.push(format!(
        "transit update-file rect-tag={rect_tag} point-tag={point_tag} -> HTTP {status} {text}"
    ));
    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    lines.push(format!(
        "file after: revn={} vern={}",
        after_revision.revn, after_revision.vern
    ));
    if let Some(after_shape) = files::find_shape_object(&after, shape_id)? {
        lines.push(format!("shape: {after_shape}"));
    }
    Ok(lines.join("\n"))
}

/// Reads one file with the answer requested as Transit and lists the tagged
/// values the deployment's Transit writer emits — the tags its reader is
/// expected to understand as well.
pub fn transit_tags(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let answer = crate::change::get_file_transit(http, config, file_id)?;
    let text = answer.to_string();
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut rest = text.as_str();
    while let Some(pos) = rest.find("~#") {
        let tail = &rest[pos + 2..];
        let tag: String = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '.' | '-' | ':'))
            .collect();
        if !tag.is_empty() {
            *counts.entry(tag).or_insert(0) += 1;
        }
        rest = tail;
    }
    let mut lines = vec![format!("transit answer of file {file_id}")];
    for (tag, count) in counts {
        lines.push(format!("  ~#{tag} x{count}"));
    }
    Ok(lines.join("\n"))
}

/// Sends one JSON `mod-obj` (x, y, width, height only — the scalars Penpot
/// accepts) followed by a `reg-objects` change naming the shape, to learn
/// whether the backend recomputes `selrect` and `points` from the box.
pub fn reg_objects_probe(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    shape_id: &str,
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&before)?;
    let shape = files::find_shape(&before, shape_id)?.ok_or_else(|| {
        PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )
    })?;
    let stored = files::find_shape_object(&before, shape_id)?.ok_or_else(|| {
        PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )
    })?;
    let Some(current) = geometry::shape_box(stored) else {
        return Err(PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} carries no numeric box"),
            false,
        ));
    };
    let rect = objects::RectBox {
        x: current.x + 10.0,
        ..current
    };
    let set = |attr: &str, val: Value| json!({ "type": "set", "attr": attr, "val": val });
    let operations = vec![
        set("x", json!(rect.x)),
        set("y", json!(rect.y)),
        set("width", json!(rect.width)),
        set("height", json!(rect.height)),
    ];
    let edit = geometry::mod_obj_set_many(&shape.page_id, shape_id, operations);
    let reg = json!({
        "type": "reg-objects",
        "page-id": shape.page_id,
        "shapes": [shape_id],
    });
    let session_id = files::new_session_id()?;
    let body = files::update_file_body(
        file_id,
        &session_id,
        revision.revn,
        revision.vern,
        &[edit, reg],
    );
    let (status, answer) = send_raw(http, config, "update-file", body)?;
    let text: String = answer.to_string().chars().take(1800).collect();
    lines.push(format!("mod-obj + reg-objects -> HTTP {status} {text}"));
    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    lines.push(format!(
        "file after: revn={} vern={}",
        after_revision.revn, after_revision.vern
    ));
    if let Some(after_shape) = files::find_shape_object(&after, shape_id)? {
        lines.push(format!("shape: {after_shape}"));
    }
    Ok(lines.join("\n"))
}

/// Probes both RPC path prefixes with a harmless read command and reports the
/// HTTP status of each, so a 404 reveals itself as a prefix mismatch.
pub fn probe(http: &dyn PenpotHttp, config: &PenpotConfig) -> String {
    let prefixes = [crate::config::DEFAULT_PATH_PREFIX, crate::config::LEGACY_PATH_PREFIX];
    let mut lines = Vec::new();
    for prefix in prefixes {
        let candidate = config.clone().with_path_prefix(prefix);
        let url = candidate.endpoint("get-teams");
        let request = PenpotRequest {
            url: url.clone(),
            token: candidate.token().to_string(),
            body: json!({}),
            encoding: BodyEncoding::Json,
            accept: BodyEncoding::Json,
        };
        match http.post_json(&request) {
            Ok(answered) => {
                let body: String = answered.body.to_string().chars().take(120).collect();
                lines.push(format!("probe {url} -> HTTP {} body={body}", answered.status));
            }
            Err(error) => lines.push(format!("probe {url} -> {error}")),
        }
    }
    lines.join("\n")
}

/// Sends an empty body to every RPC and prints status plus the first 160
/// characters of the answer. Penpot answers `params-validation` errors that
/// name the missing parameters, which is how the exact body keys are learned
/// without guessing. No call can succeed with an empty body, so this probe is
/// side-effect free.
pub fn probe_rpcs(http: &dyn PenpotHttp, config: &PenpotConfig) -> String {
    let mut lines = Vec::new();
    for command in PenpotCommand::ALL {
        let url = config.endpoint(command.rpc_name());
        let request = PenpotRequest {
            url: url.clone(),
            token: config.token().to_string(),
            body: json!({}),
            encoding: BodyEncoding::Json,
            accept: BodyEncoding::Json,
        };
        match http.post_json(&request) {
            Ok(answered) => {
                let body: String = answered.body.to_string().chars().take(160).collect();
                lines.push(format!(
                    "{} -> HTTP {} {}",
                    command.rpc_name(),
                    answered.status,
                    body
                ));
            }
            Err(error) => lines.push(format!("{} -> {error}", command.rpc_name())),
        }
    }
    lines.join("\n")
}

/// Candidate arguments per command: random UUIDs for identifiers and a probe
/// name for names. Nothing carries an id that exists in the workspace, so a
/// successful validation still ends in "not found" — no mutation is possible.
fn placeholder_args(command: PenpotCommand, uuid: &str) -> Value {
    use PenpotCommand::*;
    match command {
        GetTeams => json!({}),
        GetProjects | SearchFiles => json!({ "teamId": uuid }),
        CreateProject => json!({ "teamId": uuid, "name": "penpotter-probe" }),
        GetFile | DuplicateFile | DeleteFile => json!({ "fileId": uuid }),
        RenameFile => json!({ "fileId": uuid, "name": "penpotter-probe" }),
        GetProjectFiles | DeleteProject => json!({ "projectId": uuid }),
        RenameProject => json!({ "projectId": uuid, "name": "penpotter-probe" }),
        CreateFile => json!({ "projectId": uuid, "name": "penpotter-probe" }),
    }
}

/// Sends the adapter's own candidate body to every RPC but with random UUIDs,
/// and reports whether Penpot's validation accepted the body shape (any answer
/// other than a `params-validation` error means the keys are right).
pub fn probe_shapes(http: &dyn PenpotHttp, config: &PenpotConfig) -> String {
    let mut lines = Vec::new();
    for command in PenpotCommand::ALL {
        let uuid = match files::new_session_id() {
            Ok(uuid) => uuid,
            Err(error) => return error.text(),
        };
        let args = placeholder_args(command, &uuid);
        let body = match body::build_body(command, &args) {
            Ok(body) => body,
            Err(error) => {
                lines.push(format!("{} -> body rejected locally: {}", command.rpc_name(), error.text()));
                continue;
            }
        };
        let url = config.endpoint(command.rpc_name());
        let request = PenpotRequest {
            url: url.clone(),
            token: config.token().to_string(),
            body,
            encoding: BodyEncoding::Json,
            accept: BodyEncoding::Json,
        };
        match http.post_json(&request) {
            Ok(answered) => {
                let text: String = answered.body.to_string().chars().take(200).collect();
                let verdict = if answered.status == 400 && text.contains("params-validation") {
                    "BODY-SHAPE MISMATCH"
                } else {
                    "validation passed"
                };
                lines.push(format!(
                    "{} -> HTTP {} [{verdict}] {text}",
                    command.rpc_name(),
                    answered.status
                ));
            }
            Err(error) => lines.push(format!("{} -> {error}", command.rpc_name())),
        }
    }
    lines.join("\n")
}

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

/// Scans a `get-file` answer for representative stored objects (read-only):
/// how many shapes of each type the file holds, the first object of the
/// `path`, `group`, `bool` and `image` types, the first rotated shape and the
/// first shape whose fills name an image. Bounded per sample, so one call
/// shows the stored layout of every shape type without dumping the file.
pub fn sample_shapes(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let file = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&file)?;
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut samples: Vec<(String, Value)> = Vec::new();
    let mut rotated: Option<Value> = None;
    let mut image_fill: Option<Value> = None;
    let mut nodes = 0usize;
    for summary in files::pages(&file)? {
        let Some(page) = files::find_page(&file, &summary.id)? else {
            continue;
        };
        for (_, object) in files::page_objects(page) {
            nodes += 1;
            let kind = object
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string();
            *counts.entry(kind.clone()).or_insert(0) += 1;
            if matches!(kind.as_str(), "path" | "group" | "bool" | "image")
                && !samples.iter().any(|(name, _)| name == &kind)
            {
                samples.push((kind.clone(), object.clone()));
            }
            if rotated.is_none()
                && object
                    .get("rotation")
                    .and_then(Value::as_f64)
                    .is_some_and(|value| value != 0.0)
            {
                rotated = Some(object.clone());
            }
            if image_fill.is_none()
                && object
                    .get("fills")
                    .and_then(Value::as_array)
                    .is_some_and(|fills| {
                        fills.iter().any(|fill| {
                            fill.get("fill-image").is_some() || fill.get("fillImage").is_some()
                        })
                    })
            {
                image_fill = Some(object.clone());
            }
        }
    }
    let mut lines = vec![format!(
        "file {} revn={} vern={} shapes={nodes}",
        revision.id, revision.revn, revision.vern
    )];
    let summary: Vec<String> = counts
        .iter()
        .map(|(kind, count)| format!("{kind}={count}"))
        .collect();
    lines.push(format!("types: {}", summary.join(" ")));
    for (kind, object) in samples {
        let text: String = object.to_string().chars().take(3000).collect();
        lines.push(format!("sample {kind}: {text}"));
    }
    match rotated {
        Some(object) => {
            let text: String = object.to_string().chars().take(3000).collect();
            lines.push(format!("sample rotated: {text}"));
        }
        None => lines.push("sample rotated: none".to_string()),
    }
    match image_fill {
        Some(object) => {
            let text: String = object.to_string().chars().take(3000).collect();
            lines.push(format!("sample image-fill: {text}"));
        }
        None => lines.push("sample image-fill: none".to_string()),
    }
    Ok(lines.join("\n"))
}

/// Candidate changes for the change and object types the tools do not cover
/// yet — `move-objects`, a `path` object and a `group` object — sent one at a
/// time against a fresh revision, so Penpot's validation text names the
/// schema a change needs. Scratch file only: an accepted candidate changes
/// the file.
pub fn probe_changes(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let labels = [
        "mov-objects parent frame id",
        "mov-objects with index",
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
        let parent_id = stored
            .get("parentId")
            .and_then(Value::as_str)
            .unwrap_or(files::NIL_FRAME_ID)
            .to_string();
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
            "mov-objects parent frame id" => vec![json!({
                "type": "mov-objects", "page-id": page_id,
                "objects": [{ "id": shape.id, "parent-id": parent_id, "frame-id": frame_id }]
            })],
            "mov-objects with index" => vec![json!({
                "type": "mov-objects", "page-id": page_id,
                "objects": [{
                    "id": shape.id, "parent-id": parent_id, "frame-id": frame_id, "index": 0
                }]
            })],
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

/// Sends an empty body to candidate media RPC names on both path prefixes,
/// so the instance tells which of them exist and which parameters they name
/// as missing. No call can upload anything without a body.
pub fn probe_media_rpcs(http: &dyn PenpotHttp, config: &PenpotConfig) -> String {
    const NAMES: &[&str] = &["upload-file-media-object"];
    let legacy = config.clone().with_path_prefix(crate::config::LEGACY_PATH_PREFIX);
    let mut lines = Vec::new();
    for (label, cfg) in [("command", config), ("legacy", &legacy)] {
        for rpc in NAMES {
            match send_raw(http, cfg, rpc, json!({})) {
                Ok((status, body)) => {
                    let text: String = body.to_string().chars().take(2500).collect();
                    lines.push(format!("{label} {rpc} -> HTTP {status} {text}"));
                }
                Err(error) => lines.push(format!("{label} {rpc} -> {}", error.text())),
            }
        }
    }
    lines.join("\n")
}

