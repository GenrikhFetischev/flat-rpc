use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str, source: &str) -> Self {
        let root = std::env::temp_dir().join(format!("flat-rpc-{}-{name}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("keys.fbs"), include_str!("services/keys.fbs")).unwrap();
        fs::write(root.join("schema.fbs"), source).unwrap();
        let compiler = std::env::var_os("FLATC").unwrap_or_else(|| "flatc".into());
        let output = Command::new(compiler)
            .args(["-b", "--schema", "--bfbs-builtins", "-o"])
            .arg(&root)
            .arg(root.join("schema.fbs"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Self(root)
    }

    fn generate(&self, lang: &str, seed_existing: bool) -> Result<String, String> {
        let (flag, name) = if lang == "rust" {
            ("--rust", "rpc.rs")
        } else {
            ("--ts", "rpc.ts")
        };
        let file = self.0.join(name);
        if seed_existing {
            fs::write(&file, "unchanged").unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
            .arg("generate")
            .arg(self.0.join("schema.bfbs"))
            .arg(flag)
            .arg(&file)
            .output()
            .unwrap();
        let contents = fs::read_to_string(file).unwrap();
        if result.status.success() {
            Ok(contents)
        } else {
            assert_eq!(contents, "unchanged");
            assert_eq!(result.status.code(), Some(1));
            Err(String::from_utf8(result.stderr).unwrap())
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn shared_input_and_reordered_services_preserve_routes() {
    let a = Fixture::new("original", include_str!("services/notes.fbs"));
    let b = Fixture::new(
        "reordered",
        r#"
        include "keys.fbs";
        namespace notes;
        table Note { text:string; }
        rpc_service Archive { Get(shared.keys.NoteKey):Note; }
        rpc_service Notes {
          Preview(shared.keys.NoteKey):shared.keys.NoteKey;
          Get(shared.keys.NoteKey):Note;
        }"#,
    );
    for lang in ["rust", "ts"] {
        let output = a.generate(lang, false).unwrap();
        assert_eq!(output, b.generate(lang, false).unwrap());
        for route in [
            "notes.Notes.Get",
            "notes.Notes.Preview",
            "notes.Archive.Get",
        ] {
            assert_eq!(output.matches(route).count(), 1);
        }
    }
}

#[test]
fn rejects_ambiguous_names_for_both_targets_before_writing() {
    for (key, decl, expected) in [
        (
            "suffix",
            "rpc_service User { Get(A):A; } rpc_service UserService { Get(A):A; }",
            "notes.UserService",
        ),
        (
            "reserved",
            "rpc_service SafeService { Get(A):A; }",
            "notes.SafeService",
        ),
        (
            "trait",
            "rpc_service RpcError { Get(A):A; }",
            "notes.RpcError",
        ),
        (
            "methods",
            "rpc_service Api { GetUser(A):A; Get_User(A):A; }",
            "notes.Api.Get_User",
        ),
        (
            "keyword",
            "rpc_service Api { Match(A):A; }",
            "notes.Api.Match",
        ),
        (
            "stream",
            "rpc_service Api { Watch(A):A (streaming: \"server\"); }",
            "notes.Api.Watch",
        ),
    ] {
        let fixture = Fixture::new(key, &format!("namespace notes; table A {{}} {decl}"));
        for lang in ["ts", "rust"] {
            let error = fixture.generate(lang, true).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }
}

#[test]
fn enforces_route_length_in_bytes() {
    for n in [255, 256] {
        let name = "X".repeat(n - "Api.".len());
        let schema = Fixture::new(
            &format!("route{n}"),
            &format!("table A {{}} rpc_service Api {{ {name}(A):A; }}"),
        );
        for lang in ["ts", "rust"] {
            let output = schema.generate(lang, n > 255);
            if n == 255 {
                assert!(output.unwrap().contains(&format!("Api.{name}")));
            } else {
                assert!(output.unwrap_err().contains("255"));
            }
        }
    }
}

#[test]
fn unsupported_shapes_and_rpc_attributes_leave_outputs_untouched() {
    for (name, source, expected) in [
        ("arrays", "struct Fixed { bytes:[ubyte:4]; } table A { field:Fixed; } rpc_service Api { Get(A):A; }", "Fixed.bytes"),
        ("flags", "enum Flags:ubyte (bit_flags) { Read, Write } table A { f:Flags; } rpc_service Api { Get(A):A; }", "bit_flags"),
        ("custom", "attribute \"audit\"; table A {} rpc_service Api { Get(A):A (audit); }", "audit"),
    ] {
        let fixture = Fixture::new(name, source);
        for lang in ["rust", "ts"] {
            let error = fixture.generate(lang,true).unwrap_err();
            assert!(error.contains("Api.Get") && error.contains(expected), "{error}");
        }
    }
}

#[test]
fn unused_fixed_arrays_are_rejected_before_publication() {
    let schema = Fixture::new(
        "unused",
        "struct Fixed { bytes:[ubyte:4]; } table A {} rpc_service Api { Get(A):A; }",
    );
    for lang in ["rust", "ts"] {
        let error = schema.generate(lang, true).unwrap_err();
        assert!(error.contains("Fixed.bytes"), "{error}");
    }
}
