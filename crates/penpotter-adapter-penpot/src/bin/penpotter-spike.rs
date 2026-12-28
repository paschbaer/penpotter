//! Spike runner: proves from the command line that a Penpot file can be read
//! and modified through `get-file` + `update-file` (change protocol) without a
//! browser, a plugin or the Penpot MCP bridge.
//!
//! Usage:\n//!   penpotter-spike --file <file-id> [--rename "<new shape name>"]
//!   penpotter-spike --probe            (which RPC path prefix answers)
//!   penpotter-spike --probe-rpcs       (empty bodies: which parameters are named as missing)
//!   penpotter-spike --probe-shapes     (candidate bodies with random UUIDs: is the key set accepted)\n//!   penpotter-spike --inspect --file <file-id>  (structure inventory of the file answer)
//!
//! Environment: `PENPOTTER_PENPOT_TOKEN` (required), `PENPOTTER_PENPOT_BASE_URL`
//! (default https://design.penpot.app), `PENPOTTER_PENPOT_PATH_PREFIX`
//! (default /api/rpc/command/), `PENPOTTER_PENPOT_TIMEOUT_MS`.
//! Without `--rename` the run is read-only.

use std::process::ExitCode;

use penpotter_adapter_penpot::config::PenpotConfig;
use penpotter_adapter_penpot::spike;
use penpotter_adapter_penpot::timeout_from_env;
use penpotter_adapter_penpot::ReqwestTransport;

fn usage() -> String {
    "usage: penpotter-spike --file <file-id> [--rename <new-shape-name>] | --probe | --probe-rpcs | --probe-shapes | --inspect --file <file-id>"
        .to_string()
}

struct Args {
    file_id: Option<String>,
    rename_to: Option<String>,
    probe: bool,
    probe_rpcs: bool,
    probe_shapes: bool,
    inspect: bool,
    shapes: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut file_id: Option<String> = None;
    let mut rename_to: Option<String> = None;
    let mut probe = false;
    let mut probe_rpcs = false;
    let mut probe_shapes = false;
    let mut shapes = false;
    let mut inspect = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--probe" => probe = true,
            "--probe-rpcs" => probe_rpcs = true,
            "--probe-shapes" => probe_shapes = true,
            "--shapes" => shapes = true,
            "--inspect" => inspect = true,
            "--file" => {
                file_id = Some(args.next().ok_or_else(|| "--file needs a value".to_string())?);
            }
            "--rename" => {
                rename_to = Some(
                    args.next()
                        .ok_or_else(|| "--rename needs a value".to_string())?,
                );
            }
            "--help" | "-h" => return Err(usage()),
            other => return Err(format!("unknown argument: {other}\n{}", usage())),
        }
    }
    if probe || probe_rpcs || probe_shapes || inspect || shapes {
        return Ok(Args { file_id, rename_to, probe, probe_rpcs, probe_shapes, inspect, shapes });
    }
    match file_id {
        Some(id) => Ok(Args {
            file_id: Some(id),
            rename_to,
            probe,
            probe_rpcs,
            probe_shapes,
            inspect,
            shapes,
        }),
        None => Err(format!("missing --file (or --probe)\n{}", usage())),
    }
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(parsed) => parsed,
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
    if args.probe {
        println!("{}", spike::probe(&transport, &config));
        return ExitCode::SUCCESS;
    }
    if args.probe_rpcs {
        println!("{}", spike::probe_rpcs(&transport, &config));
        return ExitCode::SUCCESS;
    }
    if args.probe_shapes {
        println!("{}", spike::probe_shapes(&transport, &config));
        return ExitCode::SUCCESS;
    }
    let file_id = args.file_id.unwrap_or_default();
    if args.shapes {
        if file_id.is_empty() {
            eprintln!("--shapes needs --file");
            return ExitCode::from(2);
        }
        return match spike::list_shapes(&transport, &config, &file_id) {
            Ok(report) => {
                println!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.inspect {
        return match spike::inspect_file(&transport, &config, &file_id) {
            Ok(report) => {
                println!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{}", error.text());
                ExitCode::from(1)
            }
        };
    }
    match spike::run(&transport, &config, &file_id, args.rename_to.as_deref()) {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", error.text());
            ExitCode::from(1)
        }
    }
}
