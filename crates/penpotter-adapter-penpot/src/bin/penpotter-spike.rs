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
use penpotter_adapter_penpot::shapes;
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
     get-shape <file-id> <shape-id>  the penpot_get_shape projection of one shape";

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
    GetShape { file_id: String, shape_id: String },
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
        "get-shape" => {
            let file_id = need(&mut rest, "get-shape <file-id> <shape-id>")?;
            let shape_id = need(&mut rest, "get-shape <file-id> <shape-id>")?;
            Ok(Command::GetShape { file_id, shape_id })
        }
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
        Command::Probe => Ok(spike::probe(&transport, &config)),
        Command::ProbeRpcs => Ok(spike::probe_rpcs(&transport, &config)),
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
            Some(file_id) => spike::probe_add_obj(&transport, &config, file_id),
            None => Ok(spike::probe_shapes(&transport, &config)),
        },
        Command::Inspect(file_id) => spike::inspect_file(&transport, &config, file_id),
        Command::Shapes(file_id) => spike::list_shapes(&transport, &config, file_id),
        Command::Read(file_id) => spike::run(&transport, &config, file_id, None),
        Command::CreateRect(file_id) => spike::create_rect(&transport, &config, file_id),
        Command::ListShapes(file_id) => {
            shapes_call(&transport, &config, "penpot_list_shapes", json!({ "fileId": file_id }))
        }
        Command::GetShape { file_id, shape_id } => shapes_call(
            &transport,
            &config,
            "penpot_get_shape",
            json!({ "fileId": file_id, "shapeId": shape_id }),
        ),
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
            parse(&["get-shape", "f-1", "s-1"]),
            Ok(Command::GetShape { file_id, shape_id })
                if file_id == "f-1" && shape_id == "s-1"
        ));
        assert!(matches!(
            parse(&["rename", "f-1", "Spike Rectangle"]),
            Ok(Command::Rename { file_id, name }) if file_id == "f-1" && name == "Spike Rectangle"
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
    fn an_unknown_command_or_no_command_prints_the_usage() {
        assert!(parse(&["frobnicate"])
            .expect_err("unknown")
            .contains("unknown command"));
        assert!(parse(&[])
            .expect_err("no command")
            .contains("usage: penpotter-spike"));
    }
}
