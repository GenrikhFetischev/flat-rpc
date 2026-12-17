use std::{fs, process::Command};

#[test]
fn retired_flags_are_usage_errors_and_never_write_files() {
    let dir = tempfile::tempdir().unwrap();
    for input in ["schema.fbs", "schema.bfbs"] {
        let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .current_dir(dir.path())
            .args(["-s", "server", "-l", "rust", "-i", input, "-o", "out.rs"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(!dir.path().join("out.rs").exists());
    }
}

#[test]
fn rejects_bad_inputs_without_overwriting_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("rpc.rs");
    fs::write(&output, "original").unwrap();
    for (input, source, expected) in [
        ("bad.bfbs", "bad", "BFBS"),
        ("bad.fbs", "table Foo {} garbage", "bad.fbs"),
    ] {
        fs::write(dir.path().join(input), source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .current_dir(dir.path())
            .args(["generate", input, "--offline", "--rust", "rpc.rs"])
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{error}");
        assert!(error.contains(expected), "{error}");
        assert_eq!(fs::read_to_string(&output).unwrap(), "original");
    }
}
