//! Spike runner: proves from the command line that a Penpot file can be read
//! and modified through the RPC API alone (`get-file` → `update-file` → read
//! back) — no browser, no plugin, no Penpot MCP bridge.
//!
//! The CLI uses real positional subcommands (`probe`, `shapes`, `rename`, …)
//! rather than flags, so a sandbox network allowlist (`program` + `subcommand`)
//! can cover it without listing random argument values. The probe modes and
//! write diagnostics live in [`crate::probes`].
//!
//! Environment: `PENPOTTER_PENPOT_TOKEN` (required), `PENPOTTER_PENPOT_BASE_URL`
//! (default https://design.penpot.app), `PENPOTTER_PENPOT_PATH_PREFIX`
//! (default /api/rpc/command/), `PENPOTTER_PENPOT_TIMEOUT_MS`.

use serde_json::{json, Value};

use penpotter_core::PenpotterError;

use crate::change::{get_file, update_file};
use crate::config::PenpotConfig;
use crate::diagnostics;
use crate::files::{self, FileRevision, ShapeRef};
use crate::objects;
use crate::transport::PenpotHttp;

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
            lines.extend(diagnostics::describe_file(&before));
            lines.push("VERDICT: cannot read the file answer".to_string());
            return Ok(lines.join("\n"));
        }
    };
    let pages = match files::pages(&before) {
        Ok(pages) => pages,
        Err(error) => {
            lines.push(format!("file answer not understood: {}", error.text()));
            lines.extend(diagnostics::describe_file(&before));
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
    let after_shape = files::find_shape(&after, &shape.id)?;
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


/// Name and box of the rectangle `create_rect` adds.
const RECT_NAME: &str = "penpotter rect";
const RECT_BOX: objects::RectBox = objects::RectBox {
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
    let obj = objects::rect_object(&shape_id, &page_id, &frame_id, RECT_NAME, RECT_BOX);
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
    let Some(shape) = files::find_shape_object(&after, &shape_id)? else {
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
    let listed = files::find_shape_object(&after, &frame_id)?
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
    let removed = files::find_shape_object(&final_file, &shape_id)?.is_none();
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

/// Adds a probe frame with one child rect to the first page (two `add-obj`
/// changes in one `update-file`) and prints the two ids — the fixture for a
/// live recursive `penpot_delete_shape` run. Scratch file only.
pub fn make_probe_frame(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
) -> Result<String, PenpotterError> {
    let before = get_file(http, config, file_id)?;
    let revision = files::parse_revision(&before)?;
    let Some((page_id, root)) = files::first_page_with_root(&before)? else {
        return Ok(format!("file {file_id} has no page to add a frame to"));
    };
    let frame_id = files::new_uuid()?;
    let child_id = files::new_uuid()?;
    let box_ = objects::RectBox {
        x: 40.0,
        y: 260.0,
        width: 160.0,
        height: 120.0,
    };
    let frame = objects::frame_object(
        &frame_id,
        &page_id,
        &root,
        "penpotter probe frame",
        box_,
        &[child_id.as_str()],
    );
    let child = objects::rect_object(
        &child_id,
        &page_id,
        &frame_id,
        "penpotter probe child",
        box_,
    );
    let changes = [
        files::add_obj(&frame_id, &page_id, &root, frame),
        files::add_obj(&child_id, &page_id, &frame_id, child),
    ];
    let session_id = files::new_session_id()?;
    update_file(http, config, file_id, &session_id, &revision, &changes)?;
    let after = get_file(http, config, file_id)?;
    let after_revision = files::parse_revision(&after)?;
    Ok(format!(
        "probe frame: file={} page={page_id} root={root} frame={frame_id} child={child_id} revn={} -> {}",
        after_revision.id, revision.revn, after_revision.revn
    ))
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
    lines.extend(diagnostics::inspect_lines(&file));
    lines.push("shape keys:".to_string());
    lines.extend(diagnostics::shape_keys_lines(&file, &["frame", "rect"]));
    Ok(lines.join("
"))
}
