//! Architecture guard: the source tree must not reference the removed guidance
//! scaffold origin, and the crate boundaries must stay one-directional.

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

fn source_files() -> Vec<PathBuf> {
    let root = workspace_root();
    let mut files = Vec::new();
    rust_sources(&root.join("crates/penpotter-core/src"), &mut files);
    rust_sources(&root.join("crates/penpotter-mcp-server/src"), &mut files);
    files
}

#[test]
fn no_source_file_references_the_removed_scaffold_origin() {
    let files = source_files();
    assert!(
        files.len() >= 10,
        "expected the source tree, got {}",
        files.len()
    );

    let forbidden = [
        "guidance_api",
        "guidance_",
        "GUIDANCE_",
        "\"guidance\"",
        "Guidance",
        "specs/",
        "FR-",
    ];
    let mut violations = Vec::new();
    for file in &files {
        let source = std::fs::read_to_string(file).expect("source readable");
        for needle in forbidden {
            if source.contains(needle) {
                violations.push(format!("{} references {needle}", file.display()));
            }
        }
    }
    assert!(violations.is_empty(), "violations: {violations:#?}");
}

#[test]
fn crate_dependencies_point_from_the_server_to_the_ports_only() {
    let root = workspace_root();
    let server_manifest =
        std::fs::read_to_string(root.join("crates/penpotter-mcp-server/Cargo.toml"))
            .expect("server manifest readable");
    let core_manifest = std::fs::read_to_string(root.join("crates/penpotter-core/Cargo.toml"))
        .expect("core manifest readable");

    assert!(
        server_manifest.contains("penpotter-core"),
        "the server crate must depend on the port crate"
    );
    assert!(
        !core_manifest.contains("penpotter-mcp-server"),
        "the port crate must not depend on the server crate"
    );
}
