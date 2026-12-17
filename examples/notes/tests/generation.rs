#[test]
fn cargo_and_cli_emit_identical_rust_bindings() {
    assert_eq!(
        include_str!(concat!(env!("OUT_DIR"), "/rpc.rs")),
        include_str!("../generated/rpc.rs"),
    );
    assert_eq!(
        include_str!(concat!(env!("OUT_DIR"), "/schema_generated.rs")),
        include_str!("../generated/schema_generated.rs"),
    );
}
