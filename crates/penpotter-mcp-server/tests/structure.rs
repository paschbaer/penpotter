//! Architecture guard: the ported protocol layer must not reference the
//! guidance origin and the server crate must depend only on the penpotter-core
//! port surface.

use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root resolvable")
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("dir readable") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_source_file_references_the_guidance_origin() {
    let mut files = Vec::new();
    rust_sources(&workspace_root().join("crates/penpotter-core/src"), &mut files);
    rust_sources(
        &workspace_root().join("crates/penpotter-mcp-server/src"),
        &mut files,
    );
    assert!(files.len() >= 10, "expected the source tree, got {}", files.len());

    let forbidden = ["guidance_api", "guidance_", "GUIDANCE_", "\"guidance\""];
    let mut violations = Vec::new();
    for file in &files {
        let source = std::fs::read_to_string(file).expect("source readable");
        for needle in forbidden {
            if source.contains(needle) {
                violations.push(format!("{} contains {needle}", file.display()));
            }
        }
    }
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn server_crate_depends_only_on_the_core_port_crate() {
    let manifest = std::fs::read_to_string(
        workspace_root().join("crates/penpotter-mcp-server/Cargo.toml"),
    )
    .expect("manifest readable");
    let deps_section = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split('[').next())
        .expect("dependencies section present");
    let local_path_deps: Vec<&str> = deps_section
        .lines()
        .filter(|line| line.contains("path ="))
        .collect();
    assert_eq!(
        local_path_deps.len(),
        1,
        "exactly one local dependency expected: {local_path_deps:?}"
    );
    assert!(local_path_deps[0].contains("penpotter-core"), "{local_path_deps:?}");
}
