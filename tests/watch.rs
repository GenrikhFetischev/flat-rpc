use std::{
    fs,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

struct Watch(Child);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Watch {
    fn until(&mut self, mut ready: impl FnMut() -> bool) {
        let start = Instant::now();
        while !ready() {
            assert!(self.0.try_wait().unwrap().is_none(), "watch exited");
            assert!(start.elapsed() < Duration::from_secs(10), "watch timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }
}

#[test]
fn watch_tracks_transitive_includes_without_rewriting_unchanged_bindings() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let keys = dir.join("keys.fbs");
    let original = include_str!("services/keys.fbs");
    fs::write(&keys, original).unwrap();
    fs::write(dir.join("middle.fbs"), "include \"keys.fbs\";").unwrap();
    fs::write(
        dir.join("notes.fbs"),
        include_str!("services/notes.fbs").replace("keys.fbs", "middle.fbs"),
    )
    .unwrap();
    let log = dir.join("stderr");
    let mut watch = Watch(
        Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .current_dir(dir)
            .args([
                "generate",
                "--watch",
                "notes.fbs",
                "--ts",
                "out",
                "--offline",
            ])
            .stderr(Stdio::from(fs::File::create(&log).unwrap()))
            .spawn()
            .unwrap(),
    );
    let unchanged = dir.join("out/notes/note.ts");
    let payload = dir.join("out/shared/keys/scope.ts");
    watch.until(|| unchanged.exists() && payload.exists());
    let modified = || fs::metadata(&unchanged).unwrap().modified().unwrap();
    let before = modified();
    for field in ["first", "second", "lastEdit"] {
        fs::write(&keys, original.replace("label", field)).unwrap();
    }
    watch.until(|| {
        fs::read_to_string(&payload)
            .unwrap_or_default()
            .contains("lastEdit")
    });
    assert_eq!(before, modified());

    let valid = fs::read(&payload).unwrap();
    let errors = || {
        fs::read_to_string(&log)
            .unwrap()
            .matches("flat-rpc:")
            .count()
    };
    for invalid in [None, Some("invalid schema")] {
        let count = errors();
        match invalid {
            None => fs::remove_file(&keys).unwrap(),
            Some(text) => fs::write(&keys, text).unwrap(),
        }
        watch.until(|| errors() > count);
        assert_eq!(fs::read(&payload).unwrap(), valid);
    }
    fs::write(&keys, original).unwrap();
    watch.until(|| {
        fs::read_to_string(&payload)
            .unwrap_or_default()
            .contains("label")
    });
    assert_eq!(before, modified());
}

#[test]
fn watch_reports_recovery_when_an_initially_missing_include_appears() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let entry = dir.join("notes.fbs");
    let log = dir.join("reports");
    fs::write(&entry, include_str!("services/notes.fbs")).unwrap();
    let mut watch = Watch(
        Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .current_dir(dir)
            .args([
                "generate",
                "--watch",
                "notes.fbs",
                "--ts",
                "out",
                "--offline",
                "--format",
                "json",
            ])
            .stdout(fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    );
    let report = |success| {
        fs::read_to_string(&log).unwrap().lines().any(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .is_ok_and(|value| value["success"] == serde_json::Value::Bool(success))
        })
    };
    watch.until(|| report(false));
    fs::write(dir.join("keys.fbs"), include_str!("services/keys.fbs")).unwrap();
    watch.until(|| report(true));
    let adapter = dir.join("out/rpc.ts");
    assert!(adapter.exists());
    fs::write(
        &entry,
        include_str!("services/notes.fbs").replace("Preview", "Inspect"),
    )
    .unwrap();
    watch.until(|| {
        fs::read_to_string(&adapter)
            .unwrap_or_default()
            .contains("Inspect")
    });
}

#[test]
fn watch_rejects_invalid_generation_options_without_retrying() {
    for args in [
        vec![],
        vec!["--ts", "out", "--rust-role", "client"],
        vec!["--ts", "file.rs"],
    ] {
        let mut child = Watch(
            Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
                .args([
                    "generate",
                    "--watch",
                    "examples/notes/schema.fbs",
                    "--offline",
                ])
                .args(args)
                .spawn()
                .unwrap(),
        );
        let start = Instant::now();
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(!status.success());
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "watch retried invalid options"
            );
            thread::sleep(Duration::from_millis(25));
        }
    }
}

#[test]
#[cfg(unix)]
fn watch_follows_retargeted_entry_with_identical_source_and_different_includes() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for field in ["beforeEdit", "afterEdit"] {
        let root = dir.join(field);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("notes.fbs"), include_str!("services/notes.fbs")).unwrap();
        fs::write(
            root.join("keys.fbs"),
            include_str!("services/keys.fbs").replace("label", field),
        )
        .unwrap();
    }
    let entry = dir.join("entry.fbs");
    symlink("beforeEdit/notes.fbs", &entry).unwrap();
    let mut watch = Watch(
        Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .current_dir(dir)
            .args([
                "generate",
                "--watch",
                "entry.fbs",
                "--ts",
                "out",
                "--offline",
            ])
            .spawn()
            .unwrap(),
    );
    let payload = || fs::read_to_string(dir.join("out/shared/keys/scope.ts")).unwrap_or_default();
    watch.until(|| payload().contains("beforeEdit"));
    thread::sleep(Duration::from_secs(1));
    symlink("afterEdit/notes.fbs", dir.join("new.fbs")).unwrap();
    fs::rename(dir.join("new.fbs"), &entry).unwrap();
    watch.until(|| payload().contains("afterEdit"));
}
