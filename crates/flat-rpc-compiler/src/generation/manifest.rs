use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: String,
    entry: PathBuf,
    inputs: BTreeMap<PathBuf, String>,
    outputs: BTreeMap<PathBuf, String>,
}

fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(super) fn stage(
    destination: &Path,
    schema: &Path,
    sources: &[PathBuf],
    bindings: &mut Files,
    obsolete: &mut BTreeSet<PathBuf>,
    check: bool,
) -> Result<(), String> {
    let root = destination.parent().unwrap();
    let path = root.join(format!(
        ".flat-rpc-{}.json",
        destination
            .file_name()
            .unwrap()
            .to_str()
            .ok_or("invalid adapter name")?
    ));
    let mut prefix = PathBuf::new();
    for component in root.components() {
        if component == std::path::Component::ParentDir
            && !prefix.as_os_str().is_empty()
            && !prefix.is_dir()
        {
            return Err(format!("missing output ancestor {}", prefix.display()));
        }
        prefix.push(component);
        // System aliases used by std::env::temp_dir() on macOS.
        #[cfg(target_os = "macos")]
        if prefix == Path::new("/var") || prefix == Path::new("/tmp") {
            continue;
        }
        reject_link(&prefix)?;
    }
    reject_link(&path)?;
    let mut inputs = BTreeMap::new();
    for source in sources {
        let data = fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
        inputs.insert(
            source
                .strip_prefix(schema.parent().unwrap())
                .unwrap_or(source)
                .to_owned(),
            hash(&data),
        );
    }
    let outputs = bindings
        .iter()
        .map(|(p, data)| (p.strip_prefix(root).unwrap().to_owned(), hash(data)))
        .collect();
    let manifest = Manifest {
        version: env!("CARGO_PKG_VERSION").into(),
        entry: schema.file_name().unwrap().into(),
        inputs,
        outputs,
    };
    let mut tracked = match fs::read(&path) {
        Ok(bytes) => {
            serde_json::from_slice::<Manifest>(&bytes)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .outputs
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    check_ownership(root, &path, &manifest, &tracked).map_err(|e| e.to_string())?;
    for (relative, digest) in &manifest.outputs {
        owned_path(root, relative)?;
        let previous = tracked.remove(relative);
        if !check {
            verify(&root.join(relative), previous.as_ref(), Some(digest))?;
        }
    }
    for (relative, digest) in tracked {
        let declaration = destination.extension().is_some_and(|ext| ext == "js")
            && relative.to_string_lossy().ends_with(".d.ts");
        if relative.extension() != destination.extension() && !declaration {
            return Err(format!("unexpected manifest output {}", relative.display()));
        }
        let file = owned_path(root, &relative)?;
        if verify(&file, Some(&digest), None)? {
            obsolete.insert(file);
        }
    }

    bindings.insert(
        path,
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    );
    Ok(())
}

fn verify(
    file: &Path,
    previous: Option<&String>,
    desired: Option<&String>,
) -> Result<bool, String> {
    match fs::read(file) {
        Ok(data) => {
            let actual = hash(&data);
            if Some(&actual) == previous || Some(&actual) == desired {
                Ok(true)
            } else {
                Err(format!("modified or untracked output {}", file.display()))
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

// A manifest is data from disk. Validate each component before traversing it,
// including dangling links that canonicalize() cannot resolve.
fn owned_path(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut file = root.to_owned();
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return Err(format!("unsafe manifest path {}", relative.display()));
        };
        file.push(name);
        reject_link(&file)?;
    }
    Ok(file)
}

fn reject_link(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => {
            Err(format!("unsafe output link {}", path.display()))
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

// Two adapter names can produce the same flatc payload. A later schema
// change must never give one manifest permission to prune another's files.
fn check_ownership(
    root: &Path,
    path: &Path,
    manifest: &Manifest,
    tracked: &BTreeMap<PathBuf, String>,
) -> io::Result<()> {
    let entries = match fs::read_dir(if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    }) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if path.file_name() == Some(&name)
            || !text.starts_with(".flat-rpc-")
            || !text.ends_with(".json")
        {
            continue;
        }
        if !entry.file_type()?.is_file() {
            return Err(io::Error::other(format!("unsafe manifest {text}")));
        }
        let other: Manifest = serde_json::from_slice(&fs::read(entry.path())?)?;
        for file in other.outputs.keys() {
            if manifest.outputs.contains_key(file) || tracked.contains_key(file) {
                return Err(io::Error::other(format!(
                    "conflicting output {} owned by {text}",
                    file.display()
                )));
            }
        }
    }
    Ok(())
}
