use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn init(root: &std::path::Path, name: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_flat-rpc"));
    cmd.current_dir(root).args(["init", name]);
    cmd
}

#[test]
fn prompts_and_flags_offer_the_same_applications() {
    for caller in ["rust", "js"] {
        for responder in ["rust", "js"] {
            for transport in ["websocket", "in-memory"] {
                if transport == "in-memory" && caller != responder {
                    continue;
                }
                let tmp = tempfile::tempdir().unwrap();
                let root = tmp.path();
                let mut child = init(root, "interactive")
                    .stdin(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap();
                writeln!(
                    child.stdin.take().unwrap(),
                    "{caller}\n{responder}\n{transport}"
                )
                .unwrap();
                let result = child.wait_with_output().unwrap();
                assert!(result.status.success());
                let prompts = String::from_utf8(result.stderr).unwrap();
                assert!(prompts.contains("Caller") && prompts.contains("Responder"));
                if caller != responder {
                    assert!(!prompts.contains("in-memory"))
                }
                let result = init(root, "scripted")
                    .args([
                        "--json",
                        "--caller",
                        caller,
                        "--responder",
                        responder,
                        "--transport",
                        transport,
                    ])
                    .output()
                    .unwrap();
                assert!(result.status.success());
                let json: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
                assert_eq!(json["verify"], "flat-rpc verify");
                for file in ["schema.fbs", "flat-rpc.toml"] {
                    assert_eq!(
                        fs::read(root.join("interactive").join(file)).unwrap(),
                        fs::read(root.join("scripted").join(file)).unwrap()
                    );
                }
            }
        }
    }
}

#[test]
fn rejects_mixed_memory_and_preserves_existing_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let app = root.join("demo");
    let args = [
        "--caller",
        "javascript",
        "--responder",
        "rust",
        "--transport",
    ];
    assert!(!init(root, "demo")
        .args(args)
        .arg("in-memory")
        .output()
        .unwrap()
        .status
        .success());
    assert!(!app.exists());
    fs::create_dir(&app).unwrap();
    fs::write(app.join("schema.fbs"), "mine").unwrap();
    assert!(!init(root, "demo")
        .args(args)
        .arg("websocket")
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_to_string(app.join("schema.fbs")).unwrap(), "mine");
    assert_eq!(fs::read_dir(app).unwrap().count(), 1);
}

#[test]
fn verify_rejects_non_scaffold_directories_before_building() {
    let tmp = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .current_dir(tmp.path())
        .args(["verify", "--json"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["success"], false);
    assert!(report["diagnostics"][0]["message"]
        .as_str()
        .unwrap()
        .contains("flat-rpc init"));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
