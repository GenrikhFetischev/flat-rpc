use super::{check, manifest::Artifact, EXE, VERSION};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn verify(file: &mut File, expected: &str, kind: &str) -> io::Result<()> {
    file.rewind()?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err(io::Error::other(format!("{kind} checksum mismatch")));
    }
    file.rewind()
}

fn install(dir: &Path, path: &Path, artifact: &Artifact) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let url = format!(
        "https://github.com/google/flatbuffers/releases/download/v{VERSION}/{}",
        artifact.asset
    );
    let mut archive = tempfile::tempfile_in(dir)?;
    download(&url, &archive)?;
    verify(&mut archive, artifact.archive, "archive")?;
    let mut zip = zip::ZipArchive::new(archive)?;
    let mut entry = zip.by_name(EXE)?;
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    io::copy(&mut entry, &mut staged)?;
    verify(staged.as_file_mut(), artifact.executable, "executable")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        staged
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    // A concurrent installer may have published first. Verify the winner below.
    match staged.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.error),
    }
}

pub fn resolve(dir: &Path, artifact: &Artifact, offline: bool) -> Result<PathBuf, String> {
    let path = dir.join(EXE);
    let cached = || -> io::Result<()> {
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !offline => {
                install(dir, &path, artifact)?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(io::Error::other("offline cache miss"))
            }
            Err(e) => return Err(e),
            Ok(_) => (),
        }
        if !path.symlink_metadata()?.is_file() {
            return Err(io::Error::other("expected a regular cached executable"));
        }
        verify(&mut File::open(&path)?, artifact.executable, "executable")
    };
    cached().map_err(|e| format!("{}: {e}", path.display()))?;
    check(&path)
}

pub(super) fn download(url: &str, archive: &File) -> io::Result<()> {
    let status = Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--max-time",
            "120",
            "--max-filesize",
            "16777216",
        ])
        .arg(url)
        .stdout(archive.try_clone()?)
        .status()
        .map_err(|e| io::Error::other(format!("cannot run curl: {e}")))?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "download of {url} failed ({status})"
        )));
    }
    Ok(())
}
