use std::{env, process::Command};

fn main() {
    let schema = "../../protocol/schemas/errors.fbs";
    println!("cargo:rerun-if-changed={schema}");
    println!("cargo:rerun-if-env-changed=FLATC");
    let status = Command::new(env::var_os("FLATC").unwrap_or_else(|| "flatc".into()))
        .args(["--rust", "-o"])
        .arg(env::var_os("OUT_DIR").unwrap())
        .arg(schema)
        .status()
        .expect("install flatc or set FLATC to its absolute path");
    assert!(status.success(), "flatc failed to compile {schema}");
}
