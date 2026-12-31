//! Media RPC probe: which upload RPC names exist on a deployment's path
//! prefixes (empty body only, nothing is uploaded).

use serde_json::json;

use crate::change::send_raw;
use crate::config::PenpotConfig;
use crate::transport::PenpotHttp;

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
