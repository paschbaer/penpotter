//! Shape sample scan of one file (read-only): per-type counts and the stored
//! layout of the representative shapes a write tool has to produce.

use serde_json::Value;

use penpotter_core::PenpotterError;

use crate::change::get_file;
use crate::config::PenpotConfig;
use crate::files;
use crate::transport::PenpotHttp;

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
