mod manifest;
use crate::{binary_schema, resolve, Language};
use std::{
    collections::{BTreeMap, BTreeSet},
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
#[derive(Clone, Default)]
pub struct Roles {
    pub rust: Option<Role>,
    pub typescript: Option<Role>,
    pub javascript: Option<Role>,
    pub javascript_output: Option<PathBuf>,
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

/// Diagnostic category and original compiler output for command-line reporting.
#[derive(Debug)]
pub struct CompilerError {
    pub id: &'static str,
    pub message: String,
}

impl From<String> for CompilerError {
    fn from(message: String) -> Self {
        Self {
            id: "compiler.error",
            message,
        }
    }
}
impl From<&str> for CompilerError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

fn compile_schema(compiler: &Path, schema: &Path, dir: &Path) -> Result<PathBuf, CompilerError> {
    run(
        compiler,
        schema,
        dir,
        &["-b", "--schema", "--bfbs-builtins"],
    )?;
    Ok(dir.join(schema.file_name().unwrap()).with_extension("bfbs"))
}

fn run(compiler: &Path, schema: &Path, dir: &Path, flags: &[&str]) -> Result<(), CompilerError> {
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
        return Err(CompilerError {
            id: "flatc.schema",
            message: format!(
                "flatc failed for {}: {}",
                schema.display(),
                String::from_utf8_lossy(&output.stderr)
            ),
        });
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
        self.generate_with_runtime(roles, None)
    }

    pub fn generate_with_runtime(
        &self,
        roles: Roles,
        runtime: Option<&str>,
    ) -> Result<Vec<PathBuf>, String> {
        self.generate_detailed(roles, runtime)
            .map_err(|error| error.message)
    }

    /// Check fixed generation options and return the normalized Rust runtime path.
    pub fn validate_options(
        &self,
        roles: &Roles,
        runtime: Option<&str>,
    ) -> Result<Option<String>, CompilerError> {
        if runtime.is_some() && self.rust.is_none() {
            return Err("Rust runtime path requires Rust output".into());
        }
        let runtime = runtime.map(binary_schema::runtime_path).transpose()?;
        for (language, output, role, (flag, ext)) in [
            ("Rust", &self.rust, roles.rust, Language::Rust.target()),
            (
                "TypeScript",
                &self.typescript,
                roles.typescript,
                Language::TypeScript.target(),
            ),
            (
                "JavaScript",
                &roles.javascript_output,
                roles.javascript,
                ("--js", "js"),
            ),
        ] {
            if let Some(target) = output {
                if let Some(extension) = target.extension().filter(|_| !target.is_dir()) {
                    if extension != ext {
                        return Err(format!("{flag} expects a directory or .{ext} file").into());
                    }
                    if ext == "js"
                        && target.file_stem().is_some_and(|s| {
                            s.to_string_lossy().to_ascii_lowercase().ends_with(".d")
                        })
                    {
                        return Err("--js adapter name cannot end in .d.js".into());
                    }
                }
            }
            if output.is_none() && role.is_some() {
                return Err(format!("{language} role requires an output").into());
            }
        }
        if self.rust.is_none() && self.typescript.is_none() && roles.javascript_output.is_none() {
            return Err("select at least one output with --rust, --ts or --js".into());
        }
        Ok(runtime)
    }
    pub fn generate_detailed(
        &self,
        roles: Roles,
        runtime: Option<&str>,
    ) -> Result<Vec<PathBuf>, CompilerError> {
        let runtime = self.validate_options(&roles, runtime)?;
        let schema = self
            .schema
            .canonicalize()
            .map_err(|e| format!("{}: {e}", self.schema.display()))?;
        let work = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut sources = vec![schema.clone()];
        let mut outputs = Files::new();
        let mut obsolete = BTreeSet::new();
        let mut compiler = None;
        let binary = match schema.extension().and_then(|s| s.to_str()) {
            Some("bfbs") => schema.clone(),
            Some("fbs") => {
                let flatc = resolve(
                    self.flatc.as_deref(),
                    self.cache_dir.as_deref(),
                    self.offline || self.check,
                )?;
                let binary = compile_schema(&flatc, &schema, work.path())?;
                compiler = Some(flatc);
                binary
            }
            _ => return Err("expected a .fbs or .bfbs schema".into()),
        };
        let bytes = fs::read(&binary).map_err(|e| format!("{}: {e}", binary.display()))?;
        let model = binary_schema::resolve(&bytes)?;
        if compiler.is_some() {
            let base = schema.parent().unwrap();
            sources.extend(model.source_files.iter().map(|name| base.join(name)));
        }
        let js_source = work.path().join("javascript");
        for (target, language, role, js) in [
            (&self.rust, Language::Rust, roles.rust, false),
            (
                &self.typescript,
                Language::TypeScript,
                roles.typescript,
                false,
            ),
            (
                &roles.javascript_output,
                Language::TypeScript,
                roles.javascript,
                true,
            ),
        ] {
            let Some(target) = target else { continue };
            let ext = if js { "js" } else { language.target().1 };
            let directory = target.extension().is_none() || target.is_dir();
            let mut adapter = if directory {
                target.join(format!("rpc.{ext}"))
            } else {
                target.clone()
            };
            let destination = adapter.clone();
            let mut bindings = Files::new();
            let mut staged = Files::new();
            let files = if js {
                adapter = js_source
                    .join(adapter.file_name().unwrap())
                    .with_extension("ts");
                &mut staged
            } else {
                &mut bindings
            };
            // BFBS normally expects externally supplied payloads. The JS target
            // always emits a complete module tree from the same schema.
            let payload_compiler = if js && compiler.is_none() {
                Some(resolve(
                    self.flatc.as_deref(),
                    self.cache_dir.as_deref(),
                    self.offline || self.check,
                )?)
            } else {
                compiler.clone()
            };
            if let Some(flatc) = &payload_compiler {
                let stage = work.path().join(ext);
                run(
                    flatc,
                    &schema,
                    &stage,
                    &[language.target().0, "--gen-all", "--gen-object-api"],
                )?;
                collect(&stage, adapter.parent().unwrap(), files).map_err(|e| e.to_string())?;
            }
            if directory && language == Language::TypeScript && files.contains_key(&adapter) {
                adapter = adapter.with_file_name(match role.unwrap_or(Role::Client) {
                    Role::Client => "rpc-client.ts",
                    Role::Server => "rpc-server.ts",
                    Role::Both => "rpc-index.ts",
                });
            }
            use binary_schema::typescript;
            let code = match (language, role) {
                (Language::TypeScript, Some(Role::Server)) => typescript::server(&model, None)?,
                (Language::TypeScript, Some(Role::Both)) => {
                    let stem = adapter
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .ok_or("invalid TypeScript output name")?;
                    if !stem
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    {
                        return Err("unsupported TypeScript module name".into());
                    }
                    for (suffix, source) in [
                        ("contracts", typescript::contracts(&model)),
                        ("client", typescript::generate(&model, Some(stem))),
                        ("server", typescript::server(&model, Some(stem))?),
                    ] {
                        let path = adapter.with_file_name(format!("{stem}-{suffix}.ts"));
                        if files.insert(path.clone(), source.into_bytes()).is_some() {
                            return Err(format!("conflicting output {}", path.display()).into());
                        }
                    }
                    format!("export * from \"./{stem}-client.js\";\nexport * from \"./{stem}-server.js\";\n")
                }
                (Language::Rust, _) if roles.rust.is_some() || runtime.is_some() => {
                    let runtime = runtime.as_deref().unwrap_or("::flat_rpc");
                    match roles.rust.unwrap_or(Role::Server) {
                        Role::Server => binary_schema::server(&model, runtime),
                        Role::Client => binary_schema::client(&model, runtime, false)?,
                        Role::Both => {
                            let stem = adapter
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .ok_or("invalid Rust output name")?;
                            let mut entry = String::new();
                            for (suffix, source) in [
                                ("client", binary_schema::client(&model, runtime, true)?),
                                ("server", binary_schema::server(&model, runtime)),
                            ] {
                                let name = format!("{stem}-{suffix}.rs");
                                let path = adapter.with_file_name(&name);
                                if files.insert(path.clone(), source.into_bytes()).is_some() {
                                    return Err(
                                        format!("conflicting output {}", path.display()).into()
                                    );
                                }
                                entry.push_str(&format!("include!({name:?});\n"));
                            }
                            entry
                        }
                    }
                }
                _ => binary_schema::render(&model, language),
            };
            if files.insert(adapter.clone(), code.into_bytes()).is_some() {
                return Err(
                    format!("adapter conflicts with flatc output {}", adapter.display()).into(),
                );
            }
            if js {
                let dest = if directory {
                    target.as_path()
                } else {
                    target.parent().unwrap()
                };
                for (path, contents) in &staged {
                    fs::create_dir_all(path.parent().unwrap())
                        .and_then(|_| fs::write(path, contents))
                        .map_err(|e| e.to_string())?;
                }
                crate::javascript::emit(
                    work.path(),
                    self.cache_dir.as_deref(),
                    self.offline || self.check,
                )?;
                let emitted = work.path().join("esm");
                // Config globbing and TypeScript's module rules can silently
                // omit inputs. Never publish or validate an incomplete tree.
                for path in staged.keys() {
                    let relative = path.strip_prefix(&js_source).unwrap();
                    for extension in ["js", "d.ts"] {
                        let expected = relative.with_extension(extension);
                        if !emitted.join(&expected).is_file() {
                            return Err(format!(
                                "--js failed to emit {}",
                                dest.join(expected).display()
                            )
                            .into());
                        }
                    }
                }
                collect(&emitted, dest, &mut bindings).map_err(|e| e.to_string())?;
            }
            manifest::stage(
                &destination,
                &schema,
                &sources,
                &mut bindings,
                &mut obsolete,
                self.check,
            )?;
            for (path, data) in bindings {
                if outputs.insert(path.clone(), data).is_some() {
                    return Err(format!("conflicting output {}", path.display()).into());
                }
            }
        }
        publish(outputs, obsolete, self.check)?;
        sources.sort();
        sources.dedup();
        Ok(sources)
    }
}

// Resolve existing links before processing "..". Missing directories may
// still be traversed during create_dir_all, so keep those as required paths.
fn validate_outputs<'a>(files: impl Iterator<Item = &'a PathBuf>) -> io::Result<()> {
    let mut outputs = BTreeSet::new();
    let mut directories = BTreeSet::new();
    for path in files {
        let mut resolved = PathBuf::new();
        let absolute = std::path::absolute(path)?;
        let mut components = absolute.components().peekable();
        while let Some(component) = components.next() {
            if component == std::path::Component::ParentDir {
                resolved.pop();
                continue;
            }
            resolved.push(component);
            if !matches!(component, std::path::Component::Normal(_)) {
                continue;
            }
            match resolved.canonicalize() {
                Ok(existing) => resolved = existing,
                Err(e) if e.kind() == io::ErrorKind::NotFound && !resolved.is_symlink() => {}
                Err(e) => {
                    return Err(io::Error::new(
                        e.kind(),
                        format!("{}: {e}", resolved.display()),
                    ))
                }
            }
            if components.peek().is_some() {
                if resolved.is_file() {
                    return Err(io::Error::other(format!(
                        "output directory conflicts with file {}",
                        resolved.display()
                    )));
                }
                directories.insert(resolved.clone());
            }
        }
        if resolved.is_dir() || !outputs.insert(resolved.clone()) {
            return Err(io::Error::other(format!(
                "conflicting output {}",
                path.display()
            )));
        }
    }
    if let Some(path) = outputs.intersection(&directories).next() {
        return Err(io::Error::other(format!(
            "output conflicts with directory {}",
            path.display()
        )));
    }
    Ok(())
}

fn replace_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    use io::Write;
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.persist(path)?;
    Ok(())
}

fn publish(files: Files, obsolete: BTreeSet<PathBuf>, check: bool) -> Result<(), String> {
    validate_outputs(files.keys().chain(obsolete.iter())).map_err(|e| e.to_string())?;
    let mut stale = Vec::new();
    for path in &obsolete {
        if check {
            stale.push(path.display().to_string());
        } else {
            fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    // Record ownership only after the bindings are on disk.
    let mut ordered: Vec<_> = files.into_iter().collect();
    ordered.sort_by_key(|(path, _)| path.extension().is_some_and(|ext| ext == "json"));
    for (path, contents) in ordered {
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
            replace_file(&path, &contents).map_err(|e| format!("{}: {e}", path.display()))?;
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

/// Compile one source contract without publishing any bindings.
pub fn signatures(
    compiler: &Path,
    schema: &Path,
) -> Result<std::collections::BTreeMap<String, binary_schema::Signature>, CompilerError> {
    let schema = schema
        .canonicalize()
        .map_err(|e| format!("{}: {e}", schema.display()))?;
    if schema.extension().and_then(|s| s.to_str()) != Some("fbs") {
        return Err("expected a .fbs schema".into());
    }
    let work = tempfile::tempdir().map_err(|e| e.to_string())?;
    let binary = compile_schema(compiler, &schema, work.path())?;
    binary_schema::signatures(&fs::read(binary).map_err(|e| e.to_string())?).map_err(Into::into)
}
