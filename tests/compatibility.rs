use std::{
    fs,
    process::{Command, Output},
};
fn compare(previous: &str, current: &str) -> Output {
    compare_with(previous, current, &[])
}
fn compare_with(previous: &str, current: &str, args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in [("previous.fbs", previous), ("current.fbs", current)] {
        fs::write(dir.path().join(name), content).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .current_dir(dir.path())
        .args([
            "check-compatibility",
            "--previous",
            "previous.fbs",
            "--current",
            "current.fbs",
            "--offline",
        ])
        .args(args)
        .output()
        .unwrap()
}
const BASE: &str = "table A { x:int; } table B {} rpc_service Echo { Ping(A):B; }";
#[test]
fn optional_field_is_compatible_in_both_directions() {
    let result = compare(BASE, &BASE.replace("x:int;", "x:int; y:int;"));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = String::from_utf8(result.stdout).unwrap();
    assert!(report.contains("previous caller → current responder: compatible"));
    assert!(report.contains("current caller → previous responder: compatible"));
}
#[test]
fn route_removal_including_last_service_breaks_previous_callers() {
    let result = compare(BASE, "table A {x:int;} table B {}");
    assert_eq!(result.status.code(), Some(1));
    let report = String::from_utf8(result.stdout).unwrap();
    assert!(report.contains("previous caller → current responder: incompatible"));
    assert!(report.contains("missing route Echo.Ping"), "{report}");
    assert!(report.contains("current caller → previous responder: compatible"));
}
#[test]
fn signature_changes_break_both_directions() {
    for change in ["Ping(B):B", "Ping(A):A"] {
        let result = compare(BASE, &BASE.replace("Ping(A):B", change));
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&result.stdout)
                .matches("signature changed for Echo.Ping")
                .count(),
            2
        );
    }
}
#[test]
fn json_explains_renames_and_flatc_failures_in_both_directions() {
    let result = compare_with(
        BASE,
        &BASE.replace("Ping", "Pong").replace("x:int", "x:string"),
        &["--json"],
    );
    assert_eq!(result.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["success"], false);
    for (direction, route) in [
        ("previous_to_current", "Echo.Ping"),
        ("current_to_previous", "Echo.Pong"),
    ] {
        let diagnostics = &report[direction]["diagnostics"];
        assert_eq!(report[direction]["compatible"], false);
        assert_eq!(diagnostics[0]["id"], "rpc.missing_route");
        assert_eq!(diagnostics[0]["severity"], "error");
        assert!(diagnostics[0]["message"].as_str().unwrap().contains(route));
        assert_eq!(diagnostics[1]["id"], "flatc.conformance");
        assert!(diagnostics[1]["message"].as_str().unwrap().contains("A.x"));
    }
}
#[test]
fn syntax_errors_preserve_flatc_positions_for_both_commands() {
    let dir = tempfile::tempdir().unwrap();
    let bad = "table Bad {\nx:;\n}";
    fs::write(dir.path().join("current.fbs"), bad).unwrap();
    let generate = Command::new(env!("CARGO_BIN_EXE_flat-rpc"))
        .current_dir(dir.path())
        .args([
            "generate",
            "current.fbs",
            "--rust",
            "rpc.rs",
            "--offline",
            "--json",
        ])
        .output()
        .unwrap();
    for output in [generate, compare_with(BASE, bad, &["--json"])] {
        assert_eq!(output.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["success"], false);
        let error = &report["diagnostics"][0];
        assert_eq!(error["id"], "flatc.schema");
        assert_eq!(error["severity"], "error");
        assert!(error["file"].as_str().unwrap().ends_with("current.fbs"));
        assert_eq!(error["line"], 2);
        assert_eq!(error["column"], 3);
        assert!(error["message"].as_str().unwrap().contains("illegal type"));
    }
}
#[test]
fn required_fields_are_checked_on_the_reading_side() {
    let old = "table A { x:string; } table B { x:string; } rpc_service Echo { Ping(A):B; }";
    for (new, broken, safe) in [
        (
            old.replacen("x:string;", "x:string (required);", 1),
            "previous_to_current",
            "current_to_previous",
        ),
        (
            old.replace("B { x:string;", "B { x:string; y:string (required);"),
            "current_to_previous",
            "previous_to_current",
        ),
    ] {
        let result = compare_with(old, &new, &["--json"]);
        assert_eq!(result.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(report[broken]["diagnostics"][0]["id"], "rpc.required_field");
        assert_eq!(report[safe]["compatible"], true);
    }
}
#[test]
fn format_json_accepts_compatible_inputs() {
    let result = compare_with(BASE, BASE, &["--format", "json"]);
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()["success"],
        true
    );
}
#[test]
fn required_slots_apply_only_along_shared_paths() {
    let child = "table Child { name:string (required); next:Child; } ";
    let new = format!("{child}{}", BASE.replace("x:int;", "x:int; child:Child;"));
    let result = compare(BASE, &new);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    let result = compare(&new.replace(" (required)", ""), &new);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stdout).contains("required field Child"));
}
