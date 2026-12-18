use flat_rpc_build::{configure, Role};

#[test]
fn cargo_selects_rust_roles() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("bindings");
    std::env::set_var("OUT_DIR", &output);
    let schema = "../../examples/notes/schema.fbs";
    for role in [Role::Client, Role::Both] {
        assert_eq!(
            configure().role(role).generate(schema).unwrap_err(),
            format!("Rust {role:?} generation is unavailable")
        );
        assert!(!output.exists());
    }
    configure().role(Role::Server).generate(schema).unwrap();
    let adapter = std::fs::read(output.join("rpc.rs")).unwrap();
    flat_rpc_build::generate(schema).unwrap();
    assert_eq!(adapter, std::fs::read(output.join("rpc.rs")).unwrap());
}
