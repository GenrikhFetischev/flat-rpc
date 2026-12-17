use std::{fs, process::Command};

#[test]
fn rejects_bad_inputs_without_overwriting_output() {
    let dir = std::env::temp_dir().join(format!("flat-rpc-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let output = dir.join("out");
    fs::write(&output, "original").unwrap();
    for (ext, source, expected) in [
        ("bfbs", "bad", "BFBS"),
        ("fbs", "table Foo {}", "missing root_type"),
        ("fbs", "table Foo {} garbage", "expected"),
        ("fbs", "table A {} union U { A } table Root { payload:U; } root_type Root; rpc_service Api { Get(A):A; Exists(A):A; }", "ambiguous input"),
    ] {
        let path = dir.join(format!("input.{ext}"));
        fs::write(&path, source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .args(["-s", "server", "-l", "rust", "-i"])
            .arg(path).arg("-o").arg(&output).output().unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{error}");
        assert!(error.contains(expected), "{error}");
        assert_eq!(fs::read_to_string(&output).unwrap(), "original");
    }
    fs::remove_dir_all(dir).unwrap();
}
