use crate::cache;
use std::{
    fs::{self, File},
    io,
    path::Path,
    process::Command,
};

const ARCHIVE: &str = "typescript-5.9.3.tgz";
const SHA256: &str = "10e108c9cf7d5f2879053dff18515fb405abf2ccef63eaaf017d9c571687a1d3";

// Cache only the verified archive. Extract into a fresh private directory on
// every invocation so the compiler never executes unverified cached scripts.
fn unpack(work: &Path, root: &Path, offline: bool) -> io::Result<()> {
    let path = root.join(ARCHIVE);
    if !path.try_exists()? {
        if offline {
            return Err(io::Error::other(format!(
                "offline cache miss at {}",
                path.display()
            )));
        }
        fs::create_dir_all(root)?;
        let mut archive = tempfile::NamedTempFile::new_in(root)?;
        cache::download(
            &format!("https://registry.npmjs.org/typescript/-/{ARCHIVE}"),
            archive.as_file(),
        )?;
        cache::verify(archive.as_file_mut(), SHA256, ARCHIVE)?;
        if let Err(e) = archive.persist_noclobber(&path) {
            if e.error.kind() != io::ErrorKind::AlreadyExists {
                return Err(e.error);
            }
        }
    }
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("expected a regular cached archive"));
    }
    let mut archive = File::open(path)?;
    cache::verify(&mut archive, SHA256, ARCHIVE)?;
    let result = Command::new("tar")
        .current_dir(work)
        .args(["-xzf", "-"])
        .stdin(archive)
        .output()
        .map_err(|e| io::Error::other(format!("cannot run tar: {e}")))?;
    if !result.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&result.stderr)));
    }
    Ok(())
}

pub(super) fn emit(work: &Path, cache: Option<&Path>, offline: bool) -> Result<(), String> {
    let root = cache
        .map(Path::to_owned)
        .or_else(crate::default_cache)
        .ok_or("cannot locate user cache, specify --cache-dir")?;
    unpack(
        work,
        &root,
        offline || std::env::var("CARGO_NET_OFFLINE").as_deref() == Ok("true"),
    )
    .map_err(|e| format!("--js: {e}"))?;
    // A private project keeps consumer tsconfig and dependencies out of emit.
    fs::write(
        work.join("tsconfig.json"),
        r#"{
      "compilerOptions": {
        "module": "ESNext", "target": "ES2022", "strict": true,
        "declaration": true, "noCheck": true, "types": [],
        "rootDir": "javascript", "outDir": "esm"
      },
      "include": ["javascript/**/*.ts", "javascript/**/.*.ts"], "exclude": []
    }"#,
    )
    .map_err(|e| e.to_string())?;
    let result = Command::new("node")
        .current_dir(work)
        .args(["package/bin/tsc", "-p", "."])
        .output()
        .map_err(|e| format!("--js requires Node.js: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "--js emit failed: {}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    Ok(())
}
