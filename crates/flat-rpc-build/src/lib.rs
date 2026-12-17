//! Generate Rust payloads and an RPC adapter in Cargo's OUT_DIR.
use flat_rpc_compiler::Generation;
use std::{
    env,
    path::{Path, PathBuf},
};

/// Compile an entry schema and tell Cargo about its transitive includes.
/// Use the CLI to populate the compiler cache before an offline build.
pub fn generate(schema: impl AsRef<Path>) -> Result<(), String> {
    let output = env::var_os("OUT_DIR").ok_or("flat-rpc-build requires Cargo OUT_DIR")?;
    for variable in ["FLATC", "PATH", "CARGO_NET_OFFLINE"] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    let inputs = Generation {
        schema: schema.as_ref().to_owned(),
        rust: Some(PathBuf::from(output).join("rpc.rs")),
        ..Generation::default()
    }
    .generate()?;
    for input in inputs {
        println!("cargo:rerun-if-changed={}", input.display());
    }
    Ok(())
}
