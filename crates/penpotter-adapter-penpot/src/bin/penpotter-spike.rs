//! Spike runner: proves from the command line that a Penpot file can be read
//! and modified through `get-file` + `update-file` (change protocol) without a
//! browser, a plugin or the Penpot MCP bridge.
//!
//! Usage:\n//!   set PENPOTTER_PENPOT_TOKEN=<token>
//!   penpotter-spike --file <file-id> [--rename "<new shape name>"]
//!
//! Environment: `PENPOTTER_PENPOT_TOKEN` (required), `PENPOTTER_PENPOT_BASE_URL`
//! (default https://design.penpot.app), `PENPOTTER_PENPOT_TIMEOUT_MS`.
//! Without `--rename` the run is read-only.

use std::process::ExitCode;

use penpotter_adapter_penpot::config::PenpotConfig;
use penpotter_adapter_penpot::spike;
use penpotter_adapter_penpot::timeout_from_env;
use penpotter_adapter_penpot::ReqwestTransport;

fn usage() -> String {
    "usage: penpotter-spike --file <file-id> [--rename <new-shape-name>]".to_string()
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<(String, Option<String>), String> {
    let mut file_id: Option<String> = None;
    let mut rename_to: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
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
    match file_id {
        Some(id) => Ok((id, rename_to)),
        None => Err(format!("missing --file\n{}", usage())),
    }
}

fn main() -> ExitCode {
    let (file_id, rename_to) = match parse_args(std::env::args().skip(1)) {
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
    match spike::run(&transport, &config, &file_id, rename_to.as_deref()) {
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
