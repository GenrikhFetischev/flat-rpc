//! Compiler discovery for build tools. Runtime crates do not depend on this crate.
mod cache;
mod manifest;
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub const VERSION: &str = "26.12.11";
const EXE: &str = if cfg!(windows) { "flatc.exe" } else { "flatc" };

fn check(path: &Path) -> Result<PathBuf, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let output = Command::new(&path)
        .arg("--version")
        .output()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let version = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || version.trim() != format!("flatc version {VERSION}") {
        return Err(format!(
            "{}: expected flatc {VERSION}, got {:?} ({})",
            path.display(),
            version.trim(),
            output.status
        ));
    }
    Ok(path)
}

/// Resolve an explicit path, FLATC, PATH or the verified per-user cache, in order.
/// An explicit path is authoritative. Offline resolution never invokes curl.
pub fn resolve(
    explicit: Option<&Path>,
    cache_dir: Option<&Path>,
    offline: bool,
) -> Result<PathBuf, String> {
    let configured = env::var_os("FLATC");
    if let Some(path) = explicit.or_else(|| configured.as_deref().map(Path::new)) {
        return check(path).map_err(|e| {
            format!("{e}. Set --flatc or FLATC to a local flatc {VERSION} executable.")
        });
    }
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            if let Ok(compiler) = check(&dir.join(EXE)) {
                return Ok(compiler);
            }
        }
    }
    let offline = offline || env::var("CARGO_NET_OFFLINE").as_deref() == Ok("true");
    cached(env::consts::OS, env::consts::ARCH, cache_dir, offline)
        .map_err(|e| format!("flatc {VERSION}: {e}. Set --flatc or FLATC to a local executable."))
}

fn cached(os: &str, arch: &str, root: Option<&Path>, offline: bool) -> Result<PathBuf, String> {
    let artifact = manifest::artifact(os, arch)
        .ok_or_else(|| format!("no pinned compiler for {os}-{arch}"))?;
    let root = root
        .map(Path::to_owned)
        .or_else(default_cache)
        .ok_or("cannot locate user cache, specify --cache-dir")?;
    cache::resolve(
        &root.join(VERSION).join(format!("{os}-{arch}")),
        &artifact,
        offline,
    )
}

fn default_cache() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA")?)
    } else if cfg!(target_os = "macos") {
        env::home_dir()?.join("Library/Caches")
    } else {
        env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::home_dir().map(|p| p.join(".cache")))?
    };
    Some(base.join("flat-rpc"))
}

#[test]
fn unsupported_hosts_never_attempt_downloads() {
    assert!(cached("other", "x86_64", None, false)
        .unwrap_err()
        .contains("other-x86_64"));
}

mod binary_schema;
mod generation;
pub use binary_schema::{generate as generate_adapter, Language, Signature};
pub use generation::{signatures, CompilerError};
pub use generation::{Generation, Role, Roles};
mod javascript;
