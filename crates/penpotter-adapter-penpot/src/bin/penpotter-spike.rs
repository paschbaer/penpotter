//! Spike runner: proves from the command line that a Penpot file can be read
//! and modified through the RPC API alone (`get-file` → `update-file` → read
//! back) — no browser, no plugin, no Penpot MCP bridge.
//!
//! The CLI uses real positional subcommands (`probe`, `shapes`, `rename`, …)
//! rather than flags, so a sandbox network allowlist (`program` + `subcommand`)
//! can cover it without listing random argument values.
//!
//! Environment: `PENPOTTER_PENPOT_TOKEN` (required), `PENPOTTER_PENPOT_BASE_URL`
//! (default https://design.penpot.app), `PENPOTTER_PENPOT_PATH_PREFIX`
//! (default /api/rpc/command/), `PENPOTTER_PENPOT_TIMEOUT_MS`.

use std::process::ExitCode;

use penpotter_adapter_penpot::config::PenpotConfig;
use penpotter_adapter_penpot::history;
use penpotter_adapter_penpot::library;
use penpotter_adapter_penpot::shapes;
use penpotter_adapter_penpot::probes;
use penpotter_adapter_penpot::spike;
use penpotter_adapter_penpot::timeout_from_env;
use penpotter_adapter_penpot::ReqwestTransport;
use serde_json::json;

const USAGE: &str = "usage: penpotter-spike <command> [args]\n  \
     probe                     which RPC path prefix answers\n  \
     probe-rpcs                empty bodies: which parameters Penpot names as missing\n  \
     probe-history             empty bodies: which file-history RPC names exist\n  \
     snapshots <file-id>       list the saved versions of a file (read-only)\n  \
     snapshot-params <file-id> restore-file-snapshot with only the file id (validation)\n  \
     snapshot <file-id> <snapshot-id>      summarize one saved version (read-only)\n  \
     restore-snapshot <file-id> <snapshot-id>  restore a version and read the file back\n  \
     probe-shapes [file-id]    candidate RPC bodies with random UUIDs (validation only);
                               with a file id also candidate add-obj changes\n  \
     inspect <file-id>         structure inventory of a get-file answer\n  \
     shapes <file-id>          list addressable shapes\n  \
     read <file-id>            revision, pages and the shape a change would address\n  \
     rename <file-id> <name>   one mod-obj set(name) change plus read-back verification\n  \
     create-rect <file-id>     one add-obj rectangle: create, read back, remove (scratch file)\n  \
     list-shapes <file-id>     the penpot_list_shapes projection of a file (read-only)\n  \
     get-shape <file-id> <shape-id>  the penpot_get_shape projection of one shape\n  \
     raw-shape <file-id> <shape-id>  the stored object of one shape (geometry diagnostics)\n  \
     rename-shape <file-id> <shape-id> <name>  penpot_rename_shape through the tool layer\n  \
     add-rect <file-id> <name> <x> <y> <width> <height>  penpot_create_rect through the tool layer\n  \
     set-geometry <file-id> <shape-id> <key>=<value> ...  penpot_set_shape_geometry (x, y, width, height)\n  \
     set-attr <file-id> <shape-id> <attr>=<json> ...  one mod-obj with one set per argument\n  \
     delete-shape <file-id> <shape-id> [recursive]  penpot_delete_shape through the tool layer\n  \
     list-library <file-id>    the penpot_list_library projection of a file (read-only)\n  \
     make-probe-frame <file-id>  add-obj a frame with one child rect (scratch file)\
     samples <file-id>         stored objects per shape type, rotated and image-filled samples\
     tool <name> <args-json>   one MCP tool through the dispatcher (args as a JSON object)";

/// What the caller asked for.
#[derive(Debug)]
enum Command {
    Probe,
    ProbeRpcs,
    ProbeHistory,
    Snapshots(String),
    SnapshotParams(String),
    Snapshot {
        file_id: String,
        snapshot_id: String,
    },
    RestoreSnapshot {
        file_id: String,
        snapshot_id: String,
    },
    ProbeShapes(Option<String>),
    Inspect(String),
    Shapes(String),
    Read(String),
    CreateRect(String),
    ListShapes(String),
    ListLibrary(String),
    GetShape { file_id: String, shape_id: String },
    RawShape { file_id: String, shape_id: String },
    RenameShape {
        file_id: String,
        shape_id: String,
        name: String,
    },
    AddRect {
        file_id: String,
        name: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    SetAttr {
        file_id: String,
        shape_id: String,
        pairs: Vec<(String, serde_json::Value)>,
    },
    SetGeometry {
        file_id: String,
        shape_id: String,
        pairs: Vec<(String, f64)>,
    },
    TransitProbe {
        file_id: String,
        shape_id: String,
        rect_tag: String,
        point_tag: String,
    },
    RegProbe {
        file_id: String,
        shape_id: String,
    },
    TransitTags(String),
    DeleteShape {
        file_id: String,
        shape_id: String,
        recursive: bool,
    },
    MakeProbeFrame(String),
    Samples(String),
    ProbeChanges(String),
    ProbeMedia,
    Tool { name: String, args: String },
    Rename { file_id: String, name: String },
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let command = args.next().ok_or_else(|| USAGE.to_string())?;
    let mut rest = args;
    match command.as_str() {
        "probe" => Ok(Command::Probe),
        "probe-rpcs" => Ok(Command::ProbeRpcs),
        "probe-history" => Ok(Command::ProbeHistory),
        "snapshots" => Ok(Command::Snapshots(need(&mut rest, "snapshots <file-id>")?)),
        "snapshot-params" => Ok(Command::SnapshotParams(need(
            &mut rest,
            "snapshot-params <file-id>",
        )?)),
        "snapshot" => {
            let file_id = need(&mut rest, "snapshot <file-id> <snapshot-id>")?;
            let snapshot_id = need(&mut rest, "snapshot <file-id> <snapshot-id>")?;
            Ok(Command::Snapshot { file_id, snapshot_id })
        }
        "restore-snapshot" => {
            let file_id = need(&mut rest, "restore-snapshot <file-id> <snapshot-id>")?;
            let snapshot_id = need(&mut rest, "restore-snapshot <file-id> <snapshot-id>")?;
            Ok(Command::RestoreSnapshot { file_id, snapshot_id })
        }
        "probe-shapes" => Ok(Command::ProbeShapes(rest.next())),
        "inspect" => Ok(Command::Inspect(need(&mut rest, "inspect <file-id>")?)),
        "shapes" => Ok(Command::Shapes(need(&mut rest, "shapes <file-id>")?)),
        "read" => Ok(Command::Read(need(&mut rest, "read <file-id>")?)),
        "create-rect" => Ok(Command::CreateRect(need(&mut rest, "create-rect <file-id>")?)),
        "list-shapes" => Ok(Command::ListShapes(need(&mut rest, "list-shapes <file-id>")?)),
        "list-library" => Ok(Command::ListLibrary(need(&mut rest, "list-library <file-id>")?)),
        "get-shape" => {
            let file_id = need(&mut rest, "get-shape <file-id> <shape-id>")?;
            let shape_id = need(&mut rest, "get-shape <file-id> <shape-id>")?;
            Ok(Command::GetShape { file_id, shape_id })
        }
        "raw-shape" => {
            let file_id = need(&mut rest, "raw-shape <file-id> <shape-id>")?;
            let shape_id = need(&mut rest, "raw-shape <file-id> <shape-id>")?;
            Ok(Command::RawShape { file_id, shape_id })
        }
        "rename-shape" => {
            let shape_usage = "rename-shape <file-id> <shape-id> <name>";
            let file_id = need(&mut rest, shape_usage)?;
            let shape_id = need(&mut rest, shape_usage)?;
            let name = need(&mut rest, shape_usage)?;
            Ok(Command::RenameShape { file_id, shape_id, name })
        }
        "add-rect" => {
            let rect_usage = "add-rect <file-id> <name> <x> <y> <width> <height>";
            let file_id = need(&mut rest, rect_usage)?;
            let name = need(&mut rest, rect_usage)?;
            let x = need_number(&mut rest, rect_usage, "x")?;
            let y = need_number(&mut rest, rect_usage, "y")?;
            let width = need_number(&mut rest, rect_usage, "width")?;
            let height = need_number(&mut rest, rect_usage, "height")?;
            Ok(Command::AddRect { file_id, name, x, y, width, height })
        }
        "set-attr" => {
            let usage = "set-attr <file-id> <shape-id> <attr>=<json> ...";
            let file_id = need(&mut rest, usage)?;
            let shape_id = need(&mut rest, usage)?;
            let mut pairs = Vec::new();
            for raw in rest {
                let (attr, value) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("argument {raw} of `{usage}` is not attr=json"))?;
                let parsed: serde_json::Value = serde_json::from_str(value)
                    .map_err(|error| format!("value of {attr} must be JSON: {error}"))?;
                pairs.push((attr.to_string(), parsed));
            }
            if pairs.is_empty() {
                return Err(format!("missing argument for `{usage}`\n{USAGE}"));
            }
            Ok(Command::SetAttr { file_id, shape_id, pairs })
        }
        "transit-tags" => {
            Ok(Command::TransitTags(need(&mut rest, "transit-tags <file-id>")?))
        }
        "reg-probe" => {
            let usage = "reg-probe <file-id> <shape-id>";
            let file_id = need(&mut rest, usage)?;
            let shape_id = need(&mut rest, usage)?;
            Ok(Command::RegProbe { file_id, shape_id })
        }
        "transit-probe" => {
            let usage = "transit-probe <file-id> <shape-id> <rect-tag> <point-tag>";
            let file_id = need(&mut rest, usage)?;
            let shape_id = need(&mut rest, usage)?;
            let rect_tag = need(&mut rest, usage)?;
            let point_tag = need(&mut rest, usage)?;
            Ok(Command::TransitProbe { file_id, shape_id, rect_tag, point_tag })
        }
        "set-geometry" => {
            let usage = "set-geometry <file-id> <shape-id> <key>=<value> ...";
            let file_id = need(&mut rest, usage)?;
            let shape_id = need(&mut rest, usage)?;
            let mut pairs = Vec::new();
            for raw in rest {
                let (key, value) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("argument {raw} of `{usage}` is not key=value"))?;
                let parsed = value
                    .parse::<f64>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| format!("value of {key} must be a number, got {value}"))?;
                pairs.push((key.to_string(), parsed));
            }
            if pairs.is_empty() {
                return Err(format!("missing argument for `{usage}`\n{USAGE}"));
            }
            Ok(Command::SetGeometry { file_id, shape_id, pairs })
        }
        "delete-shape" => {
            let usage = "delete-shape <file-id> <shape-id> [recursive]";
            let file_id = need(&mut rest, usage)?;
            let shape_id = need(&mut rest, usage)?;
            let recursive = match rest.next() {
                None => false,
                Some(flag) if flag == "recursive" => true,
                Some(other) => {
                    return Err(format!(
                        "argument {other} of `{usage}` is not `recursive`\n{USAGE}"
                    ))
                }
            };
            Ok(Command::DeleteShape { file_id, shape_id, recursive })
        }
        "samples" => Ok(Command::Samples(need(&mut rest, "samples <file-id>")?)),
        "probe-changes" => Ok(Command::ProbeChanges(need(&mut rest, "probe-changes <file-id>")?)),
        "probe-media" => Ok(Command::ProbeMedia),
        "tool" => {
            let usage = "tool <name> <args-json>";
            let name = need(&mut rest, usage)?;
            let args = need(&mut rest, usage)?;
            Ok(Command::Tool { name, args })
        }
        "make-probe-frame" => Ok(Command::MakeProbeFrame(need(
            &mut rest,
            "make-probe-frame <file-id>",
        )?)),
        "rename" => {
            let file_id = need(&mut rest, "rename <file-id> <name>")?;
            let name = need(&mut rest, "rename <file-id> <name>")?;
            Ok(Command::Rename { file_id, name })
        }
        "--help" | "-h" | "help" => Err(USAGE.to_string()),
        other => Err(format!("unknown command: {other}\n{USAGE}")),
    }
}

fn need(args: &mut impl Iterator<Item = String>, shape: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("missing argument for `{shape}`\n{USAGE}"))
}

/// The next argument as a finite number.
fn need_number(
    args: &mut impl Iterator<Item = String>,
    shape: &str,
    key: &str,
) -> Result<f64, String> {
    let raw = need(args, shape)?;
    raw.parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("argument {key} of `{shape}` must be a number, got {raw}\n{USAGE}"))
}

fn main() -> ExitCode {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let config = match PenpotConfig::from_lookup(|key| std::env::var(key).ok()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{}", error.text());
            return ExitCode::from(1);
        }
    };
    let transport = match ReqwestTransport::new(timeout_from_env()) {
        Ok(transport) => transport,
        Err(error) => {
            eprintln!("http client: {error}");
            return ExitCode::from(1);
        }
    };

    let report = match &command {
        Command::Probe => Ok(probes::probe(&transport, &config)),
        Command::ProbeRpcs => Ok(probes::probe_rpcs(&transport, &config)),
        Command::ProbeHistory => Ok(history::probe_history_rpcs(&transport, &config)),
        Command::Snapshots(file_id) => history::list_snapshots(&transport, &config, file_id),
        Command::SnapshotParams(file_id) => {
            history::restore_snapshot_params(&transport, &config, file_id)
        }
        Command::Snapshot { file_id, snapshot_id } => {
            history::inspect_snapshot(&transport, &config, file_id, snapshot_id)
        }
        Command::RestoreSnapshot { file_id, snapshot_id } => {
            history::restore_snapshot(&transport, &config, file_id, snapshot_id)
        }
        Command::ProbeShapes(file_id) => match file_id.as_deref() {
            Some(file_id) => probes::probe_add_obj(&transport, &config, file_id),
            None => Ok(probes::probe_shapes(&transport, &config)),
        },
        Command::Inspect(file_id) => spike::inspect_file(&transport, &config, file_id),
        Command::Shapes(file_id) => spike::list_shapes(&transport, &config, file_id),
        Command::Read(file_id) => spike::run(&transport, &config, file_id, None),
        Command::CreateRect(file_id) => spike::create_rect(&transport, &config, file_id),
        Command::ListShapes(file_id) => {
            shapes_call(&transport, &config, "penpot_list_shapes", json!({ "fileId": file_id }))
        }
        Command::ListLibrary(file_id) => {
            library_call(&transport, &config, "penpot_list_library", json!({ "fileId": file_id }))
        }
        Command::GetShape { file_id, shape_id } => shapes_call(
            &transport,
            &config,
            "penpot_get_shape",
            json!({ "fileId": file_id, "shapeId": shape_id }),
        ),
        Command::RawShape { file_id, shape_id } => {
            raw_shape(&transport, &config, file_id, shape_id)
        }
        Command::RenameShape { file_id, shape_id, name } => shapes_call(
            &transport,
            &config,
            "penpot_rename_shape",
            json!({ "fileId": file_id, "shapeId": shape_id, "name": name }),
        ),
        Command::AddRect { file_id, name, x, y, width, height } => shapes_call(
            &transport,
            &config,
            "penpot_create_rect",
            json!({
                "fileId": file_id, "name": name,
                "x": x, "y": y, "width": width, "height": height
            }),
        ),
        Command::SetAttr { file_id, shape_id, pairs } => {
            probes::set_attr(&transport, &config, file_id, shape_id, pairs)
        }
        Command::TransitTags(file_id) => probes::transit_tags(&transport, &config, file_id),
        Command::RegProbe { file_id, shape_id } => {
            probes::reg_objects_probe(&transport, &config, file_id, shape_id)
        }
        Command::TransitProbe { file_id, shape_id, rect_tag, point_tag } => probes::transit_probe(
            &transport, &config, file_id, shape_id, rect_tag, point_tag,
        ),
        Command::SetGeometry { file_id, shape_id, pairs } => {
            let mut tool_args = serde_json::Map::new();
            tool_args.insert("fileId".to_string(), json!(file_id));
            tool_args.insert("shapeId".to_string(), json!(shape_id));
            for (key, value) in pairs {
                tool_args.insert(key.clone(), json!(value));
            }
            shapes_call(
                &transport,
                &config,
                "penpot_set_shape_geometry",
                serde_json::Value::Object(tool_args),
            )
        }
        Command::DeleteShape { file_id, shape_id, recursive } => {
            let mut tool_args = serde_json::Map::new();
            tool_args.insert("fileId".to_string(), json!(file_id));
            tool_args.insert("shapeId".to_string(), json!(shape_id));
            if *recursive {
                tool_args.insert("recursive".to_string(), json!(true));
            }
            shapes_call(
                &transport,
                &config,
                "penpot_delete_shape",
                serde_json::Value::Object(tool_args),
            )
        }
        Command::MakeProbeFrame(file_id) => {
            spike::make_probe_frame(&transport, &config, file_id)
        }
        Command::Samples(file_id) => probes::sample_shapes(&transport, &config, file_id),
        Command::ProbeChanges(file_id) => probes::probe_changes(&transport, &config, file_id),
        Command::ProbeMedia => Ok(probes::probe_media_rpcs(&transport, &config)),
        Command::Tool { name, args } => (|| {
            let parsed: serde_json::Value = serde_json::from_str(args).map_err(|error| {
                penpotter_core::PenpotterError::new(
                    penpotter_core::ErrorCode::InvalidArguments,
                    format!("tool args must be JSON: {error}"),
                    false,
                )
            })?;
            let client = ReqwestTransport::new(timeout_from_env()).map_err(|error| {
                penpotter_core::PenpotterError::new(
                    penpotter_core::ErrorCode::TransportUnavailable,
                    format!("http client: {error}"),
                    false,
                )
            })?;
            let dispatcher = penpotter_adapter_penpot::PenpotDispatcher::new(
                std::sync::Arc::new(client),
                config.clone(),
            );
            use penpotter_core::ToolDispatcher as _;
            let result = dispatcher.call(name, &parsed, &json!({}), None);
            let text = result["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let flag = if result["isError"].as_bool().unwrap_or(false) {
                "ERROR "
            } else {
                ""
            };
            Ok::<String, penpotter_core::PenpotterError>(format!("{flag}{text}"))
        })(),
        Command::Rename { file_id, name } => {
            spike::run(&transport, &config, file_id, Some(name.as_str()))
        }
    };
    match report {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", error.text());
            ExitCode::from(1)
        }
    }
}

/// Prints the stored object of one shape as JSON — a geometry diagnostic for
/// the spike, far larger than the compact tool projections.
fn raw_shape(
    transport: &ReqwestTransport,
    config: &PenpotConfig,
    file_id: &str,
    shape_id: &str,
) -> Result<String, penpotter_core::PenpotterError> {
    let file = penpotter_adapter_penpot::change::get_file(transport, config, file_id)?;
    match penpotter_adapter_penpot::files::find_shape_object(&file, shape_id)? {
        Some(shape) => Ok(shape.to_string()),
        None => Err(penpotter_core::PenpotterError::new(
            penpotter_core::ErrorCode::InvalidArguments,
            format!("shape {shape_id} is not in file {file_id}"),
            false,
        )),
    }
}

/// Runs one library tool through its adapter entry point and prints the
/// payload — the smoke test of `library::call` against a real file.
fn library_call(
    transport: &ReqwestTransport,
    config: &PenpotConfig,
    name: &str,
    args: serde_json::Value,
) -> Result<String, penpotter_core::PenpotterError> {
    library::call(transport, config, name, &args).map(|payload| payload.to_string())
}

/// Runs one semantic shape tool through its adapter entry point and prints the
/// payload — the smoke test of `shapes::call` against a real file.
fn shapes_call(
    transport: &ReqwestTransport,
    config: &PenpotConfig,
    name: &str,
    args: serde_json::Value,
) -> Result<String, penpotter_core::PenpotterError> {
    shapes::call(transport, config, name, &args).map(|payload| payload.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn each_subcommand_maps_onto_its_command() {
        assert!(matches!(parse(&["probe"]), Ok(Command::Probe)));
        assert!(matches!(parse(&["probe-rpcs"]), Ok(Command::ProbeRpcs)));
        assert!(matches!(parse(&["probe-history"]), Ok(Command::ProbeHistory)));
        assert!(matches!(
            parse(&["snapshots", "f-1"]),
            Ok(Command::Snapshots(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["snapshot-params", "f-1"]),
            Ok(Command::SnapshotParams(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["snapshot", "f-1", "s-1"]),
            Ok(Command::Snapshot { file_id, snapshot_id })
                if file_id == "f-1" && snapshot_id == "s-1"
        ));
        assert!(matches!(
            parse(&["restore-snapshot", "f-1", "s-1"]),
            Ok(Command::RestoreSnapshot { file_id, snapshot_id })
                if file_id == "f-1" && snapshot_id == "s-1"
        ));
        assert!(matches!(parse(&["probe-shapes"]), Ok(Command::ProbeShapes(None))));
        assert!(matches!(
            parse(&["probe-shapes", "f-1"]),
            Ok(Command::ProbeShapes(Some(id))) if id == "f-1"
        ));
        assert!(matches!(parse(&["inspect", "f-1"]), Ok(Command::Inspect(id)) if id == "f-1"));
        assert!(matches!(parse(&["shapes", "f-1"]), Ok(Command::Shapes(id)) if id == "f-1"));
        assert!(matches!(parse(&["read", "f-1"]), Ok(Command::Read(id)) if id == "f-1"));
        assert!(matches!(
            parse(&["create-rect", "f-1"]),
            Ok(Command::CreateRect(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["list-shapes", "f-1"]),
            Ok(Command::ListShapes(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["list-library", "f-1"]),
            Ok(Command::ListLibrary(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["get-shape", "f-1", "s-1"]),
            Ok(Command::GetShape { file_id, shape_id })
                if file_id == "f-1" && shape_id == "s-1"
        ));
        assert!(matches!(
            parse(&["raw-shape", "f-1", "s-1"]),
            Ok(Command::RawShape { file_id, shape_id })
                if file_id == "f-1" && shape_id == "s-1"
        ));
        assert!(matches!(
            parse(&["rename-shape", "f-1", "s-1", "Renamed"]),
            Ok(Command::RenameShape { file_id, shape_id, name })
                if file_id == "f-1" && shape_id == "s-1" && name == "Renamed"
        ));
        assert!(matches!(
            parse(&["add-rect", "f-1", "Box", "1", "2", "30", "40"]),
            Ok(Command::AddRect { x, y, width, height, .. })
                if x == 1.0 && y == 2.0 && width == 30.0 && height == 40.0
        ));
        assert!(matches!(
            parse(&["set-attr", "f-1", "s-1", "x=60", "selrect={\"x\":1}"]),
            Ok(Command::SetAttr { pairs, .. })
                if pairs.len() == 2 && pairs[0].0 == "x" && pairs[1].1["x"] == json!(1)
        ));
        assert!(matches!(
            parse(&["rename", "f-1", "Spike Rectangle"]),
            Ok(Command::Rename { file_id, name }) if file_id == "f-1" && name == "Spike Rectangle"
        ));
        assert!(matches!(
            parse(&["delete-shape", "f-1", "s-1"]),
            Ok(Command::DeleteShape { recursive: false, .. })
        ));
        assert!(matches!(
            parse(&["delete-shape", "f-1", "s-1", "recursive"]),
            Ok(Command::DeleteShape { recursive: true, .. })
        ));
        assert!(matches!(
            parse(&["make-probe-frame", "f-1"]),
            Ok(Command::MakeProbeFrame(id)) if id == "f-1"
        ));
        assert!(matches!(
            parse(&["samples", "f-1"]),
            Ok(Command::Samples(id)) if id == "f-1"
        ));
    }

    #[test]
    fn a_missing_argument_names_the_expected_shape() {
        let error = parse(&["rename", "f-1"]).expect_err("name is required");
        assert!(error.contains("rename <file-id> <name>"), "{error}");
        let error = parse(&["shapes"]).expect_err("file id is required");
        assert!(error.contains("shapes <file-id>"), "{error}");
    }

    #[test]
    fn a_bad_set_attr_or_add_rect_argument_names_the_expected_shape() {
        let error = parse(&["set-attr", "f-1", "s-1", "x"]).expect_err("no value");
        assert!(error.contains("is not attr=json"), "{error}");
        let error = parse(&["set-attr", "f-1", "s-1", "x=nope"]).expect_err("bad json");
        assert!(error.contains("must be JSON"), "{error}");
        let error = parse(&["set-attr", "f-1", "s-1"]).expect_err("no pair");
        assert!(error.contains("set-attr <file-id> <shape-id>"), "{error}");
        let error = parse(&["add-rect", "f-1", "Box", "1", "2", "wide", "4"])
            .expect_err("not a number");
        assert!(error.contains("must be a number"), "{error}");
    }

    #[test]
    fn an_unknown_command_or_no_command_prints_the_usage() {
        assert!(parse(&["frobnicate"])
            .expect_err("unknown")
            .contains("unknown command"));
        assert!(parse(&[])
            .expect_err("no command")
            .contains("usage: penpotter-spike"));
    }
}
