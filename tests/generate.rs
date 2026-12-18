use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn generate(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .current_dir(dir)
        .arg("generate")
        .args(args)
        .output()
        .unwrap()
}

fn ok(output: Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_config_and_read_only_check_agree() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    fs::write(
        dir.join("flat-rpc.toml"),
        r#"
[schemas]
entry = "schema.fbs"
[rust]
role = "server"
output = "configured/rpc.rs"
[typescript]
role = "client"
output = "configured/rpc.ts"
"#,
    )
    .unwrap();
    ok(generate(
        dir,
        &[
            "schema.fbs",
            "--rust",
            "explicit/rpc.rs",
            "--rust-role",
            "server",
            "--ts",
            "explicit/rpc.ts",
            "--offline",
        ],
    ));
    ok(generate(dir, &[]));
    for name in [
        "rpc.rs",
        "rpc.ts",
        "schema_generated.rs",
        "schema.ts",
        "notes/note.ts",
    ] {
        assert_eq!(
            fs::read(dir.join("explicit").join(name)).unwrap(),
            fs::read(dir.join("configured").join(name)).unwrap(),
            "{name}"
        );
    }
    ok(generate(dir, &["--check"]));
    let stale = dir.join("configured/rpc.rs");
    let missing = dir.join("configured/notes/note.ts");
    fs::write(&stale, "manual edit").unwrap();
    fs::remove_file(&missing).unwrap();
    let result = generate(dir, &["--check"]);
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("rpc.rs") && error.contains("note.ts"),
        "{error}"
    );
    assert_eq!(fs::read_to_string(stale).unwrap(), "manual edit");
    assert!(!missing.exists());
}

#[test]
fn build_dependencies_include_imported_schemas() {
    let dir = tempfile::tempdir().unwrap();
    let schema = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/services/notes.fbs");
    let inputs = flat_rpc_compiler::Generation {
        schema: schema.clone(),
        rust: Some(dir.path().join("rpc.rs")),
        offline: true,
        ..Default::default()
    }
    .generate()
    .unwrap();
    assert_eq!(inputs, [schema.with_file_name("keys.fbs"), schema]);
}

#[test]
fn bfbs_only_needs_pre_generated_payloads_and_no_compiler() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let schema = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/notes/schema.fbs");
    let flatc = flat_rpc_compiler::resolve(None, None, true).unwrap();
    ok(Command::new(flatc)
        .args(["-b", "--schema", "--bfbs-builtins", "-o"])
        .arg(dir)
        .arg(&schema)
        .output()
        .unwrap());
    ok(generate(
        dir,
        &[
            schema.to_str().unwrap(),
            "--rust",
            "source",
            "--rust-role",
            "server",
            "--ts",
            "source",
        ],
    ));
    ok(generate(
        dir,
        &[
            "schema.bfbs",
            "--rust-role",
            "server",
            "--ts-role",
            "client",
            "--flatc",
            "missing",
            "--rust",
            "binary",
            "--ts",
            "binary",
        ],
    ));
    for name in ["rpc.rs", "rpc.ts"] {
        assert_eq!(
            fs::read(dir.join("source").join(name)).unwrap(),
            fs::read(dir.join("binary").join(name)).unwrap()
        );
    }
}

#[test]
fn adapter_collision_cannot_partially_replace_bindings() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let result = generate(
        dir.path(),
        &["schema.fbs", "--rust", "out", "--ts", "out/schema.ts"],
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("conflicts"));
    assert!(!dir.path().join("out").exists());
}

#[test]
fn check_does_not_create_output_or_cache_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .current_dir(dir.path())
        .env_remove("FLATC")
        .env_remove("CARGO_NET_OFFLINE")
        .env("PATH", dir.path())
        .args([
            "generate",
            "schema.fbs",
            "--rust",
            "out",
            "--check",
            "--cache-dir",
            "cache",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(!dir.path().join("out").exists());
    assert!(!dir.path().join("cache").exists());
}

#[test]
fn directory_output_preserves_flatc_rpc_barrel() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("rpc.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(dir.path(), &["rpc.fbs", "--ts", "out"]));
    assert!(dir.path().join("out/rpc.ts").is_file());
    assert!(fs::read_to_string(dir.path().join("out/rpc-client.ts"))
        .unwrap()
        .contains("createClient"));
}

#[test]
fn legacy_root_union_is_not_used_for_routing() {
    let dir = tempfile::tempdir().unwrap();
    let schema = include_str!("../examples/notes/schema.fbs");
    for (out, envelope) in [
        ("modern", ""),
        ("with_root", "union Payload { NoteKey, Note, NoteStatus } table Envelope { body:Payload; } root_type Envelope;"),
    ] {
        fs::write(dir.path().join("schema.fbs"), format!("{schema}\n{envelope}")).unwrap();
        ok(generate(dir.path(), &["schema.fbs", "--offline", "--rust", out, "--ts", out]));
    }
    for adapter in ["rpc.rs", "rpc.ts"] {
        let read =
            |folder: &str| fs::read_to_string(dir.path().join(folder).join(adapter)).unwrap();
        let modern = read("modern");
        assert!(modern.contains("notes.Notes.Get") && modern.contains("notes.Notes.Exists"));
        assert_eq!(modern, read("with_root"));
    }
}

#[test]
fn explicit_roles_override_config_and_select_facade() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    fs::write(
        dir.join("flat-rpc.toml"),
        r#"
[schemas]
entry = "schema.fbs"
[rust]
output = "unused"
role = "client"
runtime_path = "my_rpc"
[typescript]
output = "out"
role = "both"
"#,
    )
    .unwrap();
    ok(generate(
        dir,
        &[
            "--rust",
            "out",
            "--rust-role",
            "server",
            "--rust-runtime-path",
            "flat_rpc",
            "--ts-role",
            "client",
            "--offline",
        ],
    ));
    assert!(!dir.join("unused").exists());
    ok(generate(
        dir,
        &[
            "schema.fbs",
            "--rust",
            "out",
            "--rust-role",
            "server",
            "--ts",
            "out",
            "--check",
        ],
    ));
    ok(generate(dir, &["--ts-role", "client"]));
    ok(generate(
        dir,
        &[
            "schema.fbs",
            "--rust",
            "unused",
            "--rust-role",
            "client",
            "--rust-runtime-path",
            "my_rpc",
            "--check",
        ],
    ));
    ok(generate(dir, &["schema.fbs", "--rust", "legacy"]));
    assert!(fs::read_to_string(dir.join("legacy/rpc.rs"))
        .unwrap()
        .contains("::flat_rpc_server::"));
}

#[test]
fn javascript_cache_failures_never_publish_partial_outputs() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let compiler = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .args(["flatc", "--offline"])
        .output()
        .unwrap();
    let flatc = std::str::from_utf8(&compiler.stdout).unwrap().trim();
    let run = |flag| {
        generate(
            dir,
            &[
                "schema.fbs",
                "--flatc",
                flatc,
                "--ts",
                "source",
                "--js",
                "out",
                "--cache-dir",
                "cache",
                flag,
            ],
        )
    };
    for flag in ["--offline", "--check"] {
        let result = run(flag);
        assert!(String::from_utf8_lossy(&result.stderr).contains("offline cache miss"));
        assert!(!dir.join("cache").exists());
    }
    fs::create_dir(dir.join("cache")).unwrap();
    fs::write(dir.join("cache/typescript-5.9.3.tgz"), "corrupt").unwrap();
    let result = run("--offline");
    assert!(String::from_utf8_lossy(&result.stderr).contains("checksum mismatch"));
    assert!(!dir.join("out").exists());
    assert!(!dir.join("source").exists());
}

#[test]
fn nested_adapter_collision_is_rejected_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let result = generate(
        dir,
        &[
            "schema.fbs",
            "--rust",
            "out/a.rs",
            "--ts",
            "out/a.rs/client.ts",
        ],
    );
    assert!(!result.status.success());
    assert!(!dir.join("out").exists());
}

#[test]
fn aliased_adapter_collision_leaves_no_files() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let schema = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/notes/schema.fbs");
    ok(
        Command::new(flat_rpc_compiler::resolve(None, None, true).unwrap())
            .args(["-b", "--schema", "--bfbs-builtins", "-o"])
            .arg(dir)
            .arg(schema)
            .output()
            .unwrap(),
    );
    fs::create_dir(dir.join("z")).unwrap();
    let check = |ts| {
        let result = generate(dir, &["schema.bfbs", "--rust", "a.rs", "--ts", ts]);
        assert!(!result.status.success());
        assert!(!dir.join("a.rs").exists());
    };
    check("z/../a.rs/b.ts");
    #[cfg(unix)]
    {
        fs::create_dir(dir.join("nested")).unwrap();
        std::os::unix::fs::symlink("../z", dir.join("nested/link")).unwrap();
        check("nested/link/../a.rs/b.ts");
    }
}

#[test]
fn responder_names_cannot_collide_with_class_constructors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("schema.fbs"),
        "table Value {} rpc_service Notes { Constructor(Value):Value; }",
    )
    .unwrap();
    for role in ["server", "both"] {
        let result = generate(
            dir.path(),
            &["schema.fbs", "--ts", "out", "--ts-role", role, "--offline"],
        );
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Notes.Constructor"));
        assert!(!dir.path().join("out").exists());
    }
}

#[test]
fn rust_name_conflicts_stop_before_publishing_payloads() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    for (service, method) in [
        ("Client", "Get"),
        ("TypeService", "Get"),
        ("Other", "New"),
        ("NotesClient", "Get"),
    ] {
        fs::write(dir.join("schema.fbs"),format!("table Key {{}} rpc_service Notes {{ Load(Key):Key; }} rpc_service {service} {{ {method}(Key):Key; }}")).unwrap();
        let result = generate(dir, &["schema.fbs", "--rust", "out", "--rust-role", "both"]);
        assert!(!result.status.success());
        assert!(!dir.join("out").exists());
    }
}

#[test]
fn generation_manifest_tracks_inputs_and_bindings() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(dir, &["schema.fbs", "--rust", "out"]));
    let manifest = fs::read_to_string(dir.join("out/.flat-rpc-rpc.rs.json")).unwrap();
    assert!(
        manifest.contains("schema.fbs")
            && manifest.contains("rpc.rs")
            && manifest.contains(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn obsolete_bindings_are_reported_before_safe_removal() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(
        dir,
        &["schema.fbs", "--rust", "out", "--rust-role", "both"],
    ));
    let obsolete = dir.join("out/rpc-client.rs");
    let result = generate(dir, &["schema.fbs", "--rust", "out", "--check"]);
    assert!(String::from_utf8_lossy(&result.stderr).contains("rpc-client.rs"));
    assert!(obsolete.exists());
    ok(generate(dir, &["schema.fbs", "--rust", "out"]));
    assert!(!obsolete.exists());
}

#[test]
fn regeneration_preserves_edited_bindings() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let args = ["schema.fbs", "--rust", "out"];
    ok(generate(dir, &args));
    let file = dir.join("out/rpc.rs");
    fs::write(&file, "edited").unwrap();
    assert!(!generate(dir, &args).status.success());
    assert_eq!(fs::read_to_string(file).unwrap(), "edited");
}

#[test]
fn cleanup_rejects_paths_outside_the_output_tree() {
    for escape in ["../victim.rs", "link/victim.rs", "absolute"] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(
            dir.join("schema.fbs"),
            include_str!("../examples/notes/schema.fbs"),
        )
        .unwrap();
        ok(generate(
            dir,
            &["schema.fbs", "--rust", "out", "--rust-role", "both"],
        ));
        let victim = dir.join("victim.rs");
        fs::rename(dir.join("out/rpc-client.rs"), &victim).unwrap();
        if escape.starts_with("link") {
            #[cfg(unix)]
            std::os::unix::fs::symlink(dir, dir.join("out/link")).unwrap();
            #[cfg(not(unix))]
            continue;
        }
        let path = dir.join("out/.flat-rpc-rpc.rs.json");
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let escape = if escape == "absolute" {
            victim.to_str().unwrap()
        } else {
            escape
        };
        manifest["outputs"][escape] = manifest["outputs"]
            .as_object_mut()
            .unwrap()
            .remove("rpc-client.rs")
            .unwrap();
        let manifest = manifest.to_string();
        fs::write(&path, manifest).unwrap();
        assert!(!generate(dir, &["schema.fbs", "--rust", "out"])
            .status
            .success());
        assert!(victim.exists());
    }
}

#[test]
fn check_reports_a_missing_manifest_without_recreating_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let schema = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/services/notes.fbs");
    let schema = schema.to_str().unwrap();
    ok(generate(dir, &[schema, "--rust", "out"]));
    let path = dir.join("out/.flat-rpc-rpc.rs.json");
    let record: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(record["inputs"]["keys.fbs"].as_str().unwrap().len(), 64);
    assert_eq!(record["outputs"]["rpc.rs"].as_str().unwrap().len(), 64);
    fs::remove_file(&path).unwrap();
    assert!(!generate(dir, &[schema, "--rust", "out", "--check"])
        .status
        .success());
    assert!(!path.exists());
}

#[test]
fn obsolete_record_cannot_delete_a_current_binding() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    let args = ["schema.fbs", "--rust", "out", "--ts", "out"];
    ok(generate(dir, &args));
    let rust = dir.join("out/.flat-rpc-rpc.rs.json");
    let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&rust).unwrap()).unwrap();
    let ts: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("out/.flat-rpc-rpc.ts.json")).unwrap()).unwrap();
    record["outputs"]["rpc.ts"] = ts["outputs"]["rpc.ts"].clone();
    fs::write(&rust, record.to_string()).unwrap();
    let binding = dir.join("out/rpc.ts");
    let original = fs::read(&binding).unwrap();
    assert!(!generate(dir, &args).status.success());
    assert_eq!(fs::read(binding).unwrap(), original);
}

#[test]
fn replacing_a_binding_leaves_other_hard_links_unchanged() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(dir, &["schema.fbs", "--rust", "out"]));
    let copy = dir.join("copy.rs");
    fs::hard_link(dir.join("out/rpc.rs"), &copy).unwrap();
    let original = fs::read(&copy).unwrap();
    ok(generate(
        dir,
        &["schema.fbs", "--rust", "out", "--rust-role", "both"],
    ));
    assert_eq!(fs::read(copy).unwrap(), original);
}

#[test]
fn shared_payloads_cannot_gain_a_second_owner() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(dir, &["schema.fbs", "--rust", "out/a.rs"]));
    assert!(!generate(dir, &["schema.fbs", "--rust", "out/b.rs"])
        .status
        .success());
    assert!(!dir.join("out/b.rs").exists());
}

#[test]
fn missing_parent_cannot_hide_edits_during_preflight() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("schema.fbs"),
        include_str!("../examples/notes/schema.fbs"),
    )
    .unwrap();
    ok(generate(dir, &["schema.fbs", "--rust", "out"]));
    let file = dir.join("out/rpc.rs");
    fs::write(&file, "edited").unwrap();
    assert!(!generate(dir, &["schema.fbs", "--rust", "missing/../out"])
        .status
        .success());
    assert_eq!(fs::read_to_string(file).unwrap(), "edited");
}
