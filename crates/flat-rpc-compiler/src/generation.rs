use crate::{binary_schema, resolve, Language};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

/// Adapter file paths determine where flatc's companion bindings go.
#[derive(Default)]
pub struct Generation {
    pub schema: PathBuf,
    pub rust: Option<PathBuf>,
    pub typescript: Option<PathBuf>,
    pub flatc: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub offline: bool,
    pub check: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Client,
    Server,
    Both,
}

impl std::str::FromStr for Role {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "client" => Ok(Self::Client),
            "server" => Ok(Self::Server),
            "both" => Ok(Self::Both),
            _ => Err(format!(
                "invalid role {value:?}, expected client, server or both"
            )),
        }
    }
}

/// Optional overrides keep existing Generation literals source compatible.
#[derive(Default)]
pub struct Roles {
    pub rust: Option<Role>,
    pub typescript: Option<Role>,
    pub javascript: Option<Role>,
    pub javascript_output: Option<PathBuf>,
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

fn run(compiler: &Path, schema: &Path, dir: &Path, flags: &[&str]) -> Result<(), String> {
    let output = Command::new(compiler)
        .args(flags)
        .arg("--bfbs-filenames")
        .arg(schema.parent().unwrap())
        .arg("-o")
        .arg(dir)
        .arg(schema)
        .output()
        .map_err(|e| format!("{}: {e}", compiler.display()))?;
    if !output.status.success() {
        return Err(format!(
            "flatc failed for {}: {}",
            schema.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

fn collect(dir: &Path, dest: &Path, files: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), &path, files)?;
        } else if files
            .insert(path.clone(), fs::read(entry.path())?)
            .is_some()
        {
            return Err(io::Error::other(format!(
                "conflicting output {}",
                path.display()
            )));
        }
    }
    Ok(())
}

impl Generation {
    /// Stage and validate all outputs before comparing or publishing any files.
    /// Returns source dependencies for Cargo's rerun-if-changed directives.
    pub fn generate(&self) -> Result<Vec<PathBuf>, String> {
        self.generate_with(Roles::default())
    }

    pub fn generate_with(&self, roles: Roles) -> Result<Vec<PathBuf>, String> {
        for (language, output, role, supported) in [
            ("Rust", &self.rust, roles.rust, Some(Role::Server)),
            (
                "TypeScript",
                &self.typescript,
                roles.typescript,
                Some(Role::Client),
            ),
            (
                "JavaScript",
                &roles.javascript_output,
                roles.javascript,
                None,
            ),
        ] {
            if output.is_none() {
                if role.is_some() {
                    return Err(format!("{language} role requires an output"));
                }
                continue;
            }
            let selected = role.or(supported).unwrap_or(Role::Client);
            if Some(selected) != supported {
                return Err(format!("{language} {selected:?} generation is unavailable"));
            }
        }
        if self.rust.is_none() && self.typescript.is_none() {
            return Err("select at least one output with --rust or --ts".into());
        }
        let schema = self
            .schema
            .canonicalize()
            .map_err(|e| format!("{}: {e}", self.schema.display()))?;
        let work = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut sources = vec![schema.clone()];
        let mut files = Files::new();
        let mut compiler = None;
        let binary = match schema.extension().and_then(|s| s.to_str()) {
            Some("bfbs") => schema.clone(),
            Some("fbs") => {
                let flatc = resolve(
                    self.flatc.as_deref(),
                    self.cache_dir.as_deref(),
                    self.offline || self.check,
                )?;
                run(
                    &flatc,
                    &schema,
                    work.path(),
                    &["-b", "--schema", "--bfbs-builtins"],
                )?;
                compiler = Some(flatc);
                work.path()
                    .join(schema.file_name().unwrap())
                    .with_extension("bfbs")
            }
            _ => return Err("expected a .fbs or .bfbs schema".into()),
        };
        let bytes = fs::read(&binary).map_err(|e| format!("{}: {e}", binary.display()))?;
        let model = binary_schema::resolve(&bytes)?;
        if compiler.is_some() {
            let base = schema.parent().unwrap();
            sources.extend(model.source_files.iter().map(|name| base.join(name)));
        }
        for (target, language) in [
            (&self.rust, Language::Rust),
            (&self.typescript, Language::TypeScript),
        ] {
            let Some(target) = target else { continue };
            let (flag, ext) = language.target();
            let directory = target.extension().is_none() || target.is_dir();
            let mut adapter = if directory {
                target.join(format!("rpc.{ext}"))
            } else if target.extension().is_some_and(|s| s == ext) {
                target.clone()
            } else {
                return Err(format!("{flag} expects a directory or .{ext} file"));
            };
            let code = binary_schema::render(&model, language);
            if let Some(flatc) = &compiler {
                let stage = work.path().join(ext);
                run(
                    flatc,
                    &schema,
                    &stage,
                    &[flag, "--gen-all", "--gen-object-api"],
                )?;
                collect(&stage, adapter.parent().unwrap(), &mut files)
                    .map_err(|e| e.to_string())?;
            }
            if directory && language == Language::TypeScript && files.contains_key(&adapter) {
                adapter = target.join("rpc-client.ts");
            }
            if files.insert(adapter.clone(), code.into_bytes()).is_some() {
                return Err(format!(
                    "adapter conflicts with flatc output {}",
                    adapter.display()
                ));
            }
        }
        publish(files, self.check)?;
        sources.sort();
        sources.dedup();
        Ok(sources)
    }
}

fn publish(files: Files, check: bool) -> Result<(), String> {
    for path in files.keys() {
        if path.is_dir() {
            return Err(format!(
                "output conflicts with directory {}",
                path.display()
            ));
        }
        for parent in path.ancestors().skip(1) {
            if files.contains_key(parent) || parent.is_file() {
                return Err(format!(
                    "output {} conflicts with file {}",
                    path.display(),
                    parent.display()
                ));
            }
        }
    }
    let mut stale = Vec::new();
    for (path, contents) in files {
        match fs::read(&path) {
            Ok(existing) if existing == contents => continue,
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(format!("{}: {e}", path.display()))
            }
            _ => {}
        }
        if check {
            stale.push(path.display().to_string());
        } else {
            fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::write(&path, contents))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "missing or stale generated files:\n{}",
            stale.join("\n")
        ))
    }
}
