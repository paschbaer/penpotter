//! Spike: prove that a file can be read and modified through the REST API
//! alone (`get-file` → `update-file` with a `mod-obj` change → `get-file`
//! again), without a browser, a plugin or the Penpot MCP bridge.
//!
//! The flow is deliberately conservative: it touches exactly one attribute
//! (`name`) of one existing shape and verifies the effect by reading the file
//! back. Three probe modes exist to learn the API without guessing:
//! `--probe` (path prefix), `--probe-rpcs` (empty bodies → which parameters
//! Penpot names as missing) and `--probe-shapes` (candidate bodies carrying
//! random UUIDs, so nothing can be found or modified).

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::body;
use crate::change::{get_file, send_raw, update_file};
use crate::config::PenpotConfig;
use crate::files::{self, FileRevision, ShapeRef};
use crate::geometry;
use crate::rpc::PenpotCommand;
use crate::transport::{PenpotHttp, PenpotRequest};

/// Runs the spike: read the file, optionally rename one shape, read back.
/// Returns a human-readable diagnostic report; the caller prints it.
pub fn run(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    rename_to: Option<&str>,
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let revision = match files::parse_revision(&before) {
        Ok(revision) => revision,
        Err(error) => {
            lines.push(format!("file answer not understood: {}", error.text()));
            lines.extend(files::describe_file(&before));
            lines.push("VERDICT: cannot read the file answer".to_string());
            return Ok(lines.join("\n"));
        }
    };
    let pages = match files::pages(&before) {
        Ok(pages) => pages,
        Err(error) => {
            lines.push(format!("file answer not understood: {}", error.text()));
            lines.extend(files::describe_file(&before));
            lines.push("VERDICT: cannot read the file answer".to_string());
            return Ok(lines.join("\n"));
        }
    };
    lines.push(format!(
        "file {} revn={} vern={} pages={}",
        revision.id,
        revision.revn,
        revision.vern,
        pages.len()
    ));
    for page in &pages {
        lines.push(format!(
            "  page {} name={:?} objects={}",
            page.id, page.name, page.objects
        ));
    }
    let Some(shape) = files::select_shape(&before)? else {
        lines.push("no shape to address: the file has no editable object".to_string());
        return Ok(lines.join("\n"));
    };
    lines.push(format!(
        "  shape {} page={} type={} name={:?}",
        shape.id, shape.page_id, shape.kind, shape.name
    ));

    let Some(new_name) = rename_to else {
        lines.push("read-only run: pass --rename <name> to send one mod-obj change".to_string());
        return Ok(lines.join("\n"));
    };

    let session_id = files::new_session_id()?;
    let change = files::mod_obj_set(&shape.page_id, &shape.id, "name", json!(new_name));
    let answer = update_file(http, config, file_id, &session_id, &revision, &[change])?;
    lines.push(format!(
        "update-file sent: session={} change=mod-obj set name={:?}",
        session_id, new_name
    ));
    lines.push(format!(
        "update-file answered: {}",
        summarize(&answer)
    ));

    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let after_shape = files::find_shape(&after, &shape.id);
    lines.push(format!(
        "file after: revn={} vern={}",
        after_revision.revn, after_revision.vern
    ));
    let verdict = judge(&shape, new_name, &after_shape, &revision, &after_revision);
    lines.push(verdict);
    Ok(lines.join("\n"))
}

/// Lists the addressable shapes of a file (`--shapes`): one line per shape.
pub fn list_shapes(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let file = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&file)?;
    let shapes = files::list_shapes(&file)?;
    let mut lines = vec![format!(
        "file {} revn={} vern={} shapes={}",
        revision.id,
        revision.revn,
        revision.vern,
        shapes.len()
    )];
    for shape in shapes.iter().take(60) {
        lines.push(format!(
            "  {} type={} name={:?} page={}",
            shape.id, shape.kind, shape.name, shape.page_id
        ));
    }
    if shapes.len() > 60 {
        lines.push(format!("  … and {} more", shapes.len() - 60));
    }
    Ok(lines.join("\n"))
}

fn summarize(answer: &Value) -> String {
    let revn = answer.get("revn").and_then(Value::as_u64);
    let vern = answer.get("vern").and_then(Value::as_u64);
    match (revn, vern) {
        (Some(revn), Some(vern)) => format!("revn={revn} vern={vern}"),
        _ => "no revision in the answer".to_string(),
    }
}

fn judge(
    before: &ShapeRef,
    new_name: &str,
    after_shape: &Option<ShapeRef>,
    before_rev: &FileRevision,
    after_rev: &FileRevision,
) -> String {
    match after_shape {
        Some(after) if after.name == new_name => format!(
            "VERDICT: change applied — shape {} is now named {:?} (revn {} -> {})",
            after.id, after.name, before_rev.revn, after_rev.revn
        ),
        Some(after) => format!(
            "VERDICT: change NOT applied — shape {} is still named {:?} (was {:?}), revn {} -> {}",
            after.id, after.name, before.name, before_rev.revn, after_rev.revn
        ),
        None => format!(
            "VERDICT: shape {} disappeared after the change (revn {} -> {})",
            before.id, before_rev.revn, after_rev.revn
        ),
    }
}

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
    let shape = files::find_shape(&before, shape_id).ok_or_else(|| {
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
    if let Some(stored) = files::find_shape_object(&after, shape_id) {
        lines.push(format!("shape: {stored}"));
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

/// Name and box of the rectangle `create_rect` adds.
const RECT_NAME: &str = "penpotter rect";
const RECT_BOX: files::RectBox = files::RectBox {
    x: 0.0,
    y: 0.0,
    width: 120.0,
    height: 80.0,
};

/// Proves `add-obj` end to end: adds one rectangle to the first page, reads
/// the file back to check the shape and its geometry, removes it again with
/// `del-obj` and reads back that it is gone. Every accepted change bumps the
/// file revision, so point this at a scratch file only.
pub fn create_rect(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let mut lines = Vec::new();
    let before = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some((page_id, frame_id)) = files::first_page_with_root(&before)? else {
        return Ok(format!("file {file_id} has no page to add a shape to"));
    };
    let shape_id = files::new_uuid()?;
    let obj = files::rect_object(&shape_id, &page_id, &frame_id, RECT_NAME, RECT_BOX);
    let change = files::add_obj(&shape_id, &page_id, &frame_id, obj);
    lines.push(format!(
        "add-obj on file {} revn={} vern={} page={page_id} frame={frame_id} obj={shape_id}",
        revision.id, revision.revn, revision.vern
    ));

    let session_id = files::new_session_id()?;
    let answer = update_file(http, config, file_id, &session_id, &revision, &[change])?;
    lines.push(format!("update-file -> {}", summarize(&answer)));

    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    let Some(shape) = files::find_shape_object(&after, &shape_id) else {
        lines.push(format!(
            "read-back: revn={} the shape {shape_id} is NOT in the file",
            after_revision.revn
        ));
        lines.push("VERDICT: add-obj did not create the shape".to_string());
        return Ok(lines.join("\n"));
    };
    let geometry_ok = [
        ("x", RECT_BOX.x),
        ("y", RECT_BOX.y),
        ("width", RECT_BOX.width),
        ("height", RECT_BOX.height),
    ]
    .iter()
    .all(|(key, expected)| shape.get(*key).and_then(Value::as_f64) == Some(*expected));
    lines.push(format!(
        "read-back: revn={} shape present: id={shape_id} type={} name={:?} {} (geometry {})",
        after_revision.revn,
        shape.get("type").and_then(Value::as_str).unwrap_or("?"),
        shape.get("name").and_then(Value::as_str).unwrap_or_default(),
        files::geometry_line(shape),
        if geometry_ok { "matches" } else { "differs" }
    ));
    let listed = files::find_shape_object(&after, &frame_id)
        .and_then(|frame| frame.get("shapes"))
        .and_then(Value::as_array)
        .map(|ids| ids.iter().any(|id| id.as_str() == Some(shape_id.as_str())))
        .unwrap_or(false);
    lines.push(format!("parent frame lists the new shape: {listed}"));

    let session_id = files::new_session_id()?;
    let delete = files::del_obj(&page_id, &shape_id);
    let answer = update_file(http, config, file_id, &session_id, &after_revision, &[delete])?;
    lines.push(format!("del-obj -> {}", summarize(&answer)));

    let final_file = get_file(http, config, file_id)?;
    let final_revision = files::parse_revision(&final_file)?;
    let removed = files::find_shape_object(&final_file, &shape_id).is_none();
    lines.push(format!(
        "read-back: revn={} shape present: {}",
        final_revision.revn,
        if removed { "no" } else { "yes" }
    ));
    lines.push(format!(
        "VERDICT: {}",
        if removed && geometry_ok {
            "add-obj created the rectangle with the sent geometry, del-obj removed it"
        } else if removed {
            "add-obj created and del-obj removed the shape, but the geometry differs"
        } else {
            "del-obj left the shape behind"
        }
    ));
    Ok(lines.join("\n"))
}

/// Prints the structure inventory of one `get-file` answer: key names and
/// types of `top-level` and `data`, plus the first entry of every collection.
/// Used to learn a deployment's answer shape without guessing.
pub fn inspect_file(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let file = get_file(http, config, file_id)?;
    let mut lines = vec![format!("file {file_id}")];
    lines.extend(files::inspect_lines(&file));
    lines.push("shape keys:".to_string());
    lines.extend(files::shape_keys_lines(&file, &["frame", "rect"]));
    Ok(lines.join("
"))
}
