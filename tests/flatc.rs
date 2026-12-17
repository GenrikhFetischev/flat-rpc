#![cfg(unix)]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flat-rpc-flatc-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn compiler(&self, dir: &str, version: &str) -> PathBuf {
        let dir = self.0.join(dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("flatc");
        fs::write(
            &path,
            format!("#!/bin/sh\necho 'flatc version {version}'\n"),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }
    fn online(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_flat-rpc"));
        cmd.current_dir(&self.0)
            .args(["flatc", "--cache-dir", "cache"])
            .env_remove("CARGO_NET_OFFLINE")
            .env_remove("FLATC")
            .env(
                "PATH",
                std::env::join_paths([self.0.join("first"), self.0.join("second")]).unwrap(),
            );
        cmd
    }
    fn command(&self) -> Command {
        let mut cmd = self.online();
        cmd.arg("--offline");
        cmd
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn resolves(cmd: &mut Command, expected: &Path) {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        expected.canonicalize().unwrap().to_str().unwrap()
    );
}
fn fails(cmd: &mut Command, expected: &str) {
    let output = cmd.output().unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains(expected), "{error}");
    assert!(output.stdout.is_empty());
}
#[test]
fn explicit_compiler_wins_and_never_falls_back() {
    let f = Fixture::new("explicit");
    f.compiler("first", "26.12.11");
    let env = f.compiler("env", "26.12.11");
    let chosen = f.compiler("my tools", "26.12.11");
    resolves(
        f.command()
            .env("FLATC", &env)
            .args(["--flatc", "my tools/flatc"]),
        &chosen,
    );
    resolves(f.command().env("FLATC", &env), &env);
    for expected in ["missing/flatc", "26.12.11", "--flatc"] {
        fails(f.command().env("FLATC", "missing/flatc"), expected);
    }
    fails(
        f.command().arg("--flatc").arg(f.compiler("bad", "1.2.3")),
        "1.2.3",
    );
}
#[test]
fn searches_past_incompatible_versions_and_reports_offline_misses() {
    let f = Fixture::new("path");
    f.compiler("first", "1.2.3");
    fails(&mut f.command(), "26.12.11");
    fails(&mut f.command(), "--flatc");
    assert!(!f.0.join("cache").exists());
    let second = f.compiler("second", "26.12.11");
    resolves(&mut f.command(), &second);
}

#[cfg(any(
    all(target_os = "linux", target_arch = "x86_64"),
    all(
        target_os = "macos",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )
))]
#[test]
fn corrupted_download_never_reaches_extraction() {
    let f = Fixture::new("download");
    let curl = f.compiler("first", "fake archive");
    fs::rename(curl, f.0.join("first/curl")).unwrap();
    fails(&mut f.online(), "archive checksum mismatch");
}

#[cfg(any(
    all(target_os = "linux", target_arch = "x86_64"),
    all(
        target_os = "macos",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )
))]
#[test]
fn corrupted_cached_compiler_is_not_executed() {
    let f = Fixture::new("corrupt");
    let dir = format!(
        "cache/26.12.11/{}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let path = f.compiler(&dir, "26.12.11");
    fs::write(
        &path,
        "#!/bin/sh\n: > executed\necho 'flatc version 26.12.11'\n",
    )
    .unwrap();
    fails(&mut f.command(), "executable checksum mismatch");
    assert!(!f.0.join("executed").exists());
}

#[test]
fn offline_settings_prevent_even_attempted_downloads() {
    let f = Fixture::new("offline");
    let curl = f.compiler("first", "fake");
    fs::write(&curl, "#!/bin/sh\n: > attempted\nexit 1\n").unwrap();
    fs::rename(curl, f.0.join("first/curl")).unwrap();
    fails(&mut f.command(), "26.12.11");
    fails(f.online().env("CARGO_NET_OFFLINE", "true"), "26.12.11");
    assert!(!f.0.join("attempted").exists());
}
