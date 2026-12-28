//! catalog-dump: prints the embedded frozen tool catalog as pretty JSON.

fn main() {
    let catalog: serde_json::Value = serde_json::from_str(penpotter_mcp_server::CATALOG_JSON)
        .expect("embedded frozen tool catalog parses");
    println!(
        "{}",
        serde_json::to_string_pretty(&catalog).expect("catalog serializes")
    );
}
