use std::{fs, process::Command};

#[test]
fn rust_roles_share_a_framed_connection() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let schema = include_str!("../../../examples/notes/schema.fbs");
    fs::write(
        dir.join("schema.fbs"),
        format!("{schema}\nrpc_service Default {{ Fetch(NoteKey):Note; }}"),
    )
    .unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            r#"
[package]
name="consumer"
version="0.0.0"
edition="2021"
[dependencies]
rpc={{package="flat-rpc",path="{}/flat-rpc",default-features=false,features=["client"]}}
flatbuffers="=26.12.11"
tokio={{version="1",features=["rt","macros"]}}
[features]
both=["rpc/server","rpc/in-memory"]
[build-dependencies]
flat-rpc-build={{path="{}/flat-rpc-build"}}
"#,
            crates.to_string_lossy().replace('\\', "/"),
            crates.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap();
    fs::write(
        dir.join("build.rs"),
        r#"
use flat_rpc_build::{configure,Role};
fn main(){
let role=if cfg!(feature="both"){Role::Both}else{Role::Client};
configure().role(role).runtime_path("rpc").generate("schema.fbs").unwrap();
}"#,
    )
    .unwrap();
    fs::create_dir(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), include_str!("fixtures/consumer.rs")).unwrap();
    for args in [
        vec!["test", "--features", "both"],
        vec!["check"],
        vec!["tree", "-e", "normal"],
    ] {
        let result = Command::new(env!("CARGO"))
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(!String::from_utf8_lossy(&result.stdout).contains("flat-rpc-server"));
    }
}
