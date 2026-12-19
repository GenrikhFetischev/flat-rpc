use flat_rpc_compiler::{Generation, Role, Roles};
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(clap::Args, Debug, Default)]
pub struct Options {
    /// Source schema or precompiled BFBS. Omit to use flat-rpc.toml.
    schema: Option<PathBuf>,
    #[arg(long, conflicts_with = "schema")]
    config: Option<PathBuf>,
    /// Rust adapter file or output directory.
    #[arg(long)]
    rust: Option<PathBuf>,
    /// TypeScript adapter file or output directory.
    #[arg(long)]
    ts: Option<PathBuf>,
    /// ESM adapter file or output directory, including .d.ts declarations.
    #[arg(long)]
    js: Option<PathBuf>,
    #[arg(long, value_name = "client|server|both")]
    rust_role: Option<Role>,
    #[arg(long)]
    rust_runtime_path: Option<String>,
    #[arg(long, value_name = "client|server|both")]
    ts_role: Option<Role>,
    #[arg(long, value_name = "client|server|both")]
    js_role: Option<Role>,
    #[arg(long)]
    flatc: Option<PathBuf>,
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    #[arg(long)]
    offline: bool,
    /// Report missing or changed bindings without writing outputs or downloading flatc.
    #[arg(long)]
    check: bool,
    /// Regenerate after edits to the entry schema or its includes.
    #[arg(long, conflicts_with = "check")]
    watch: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schemas: Schemas,
    rust: Option<Target>,
    typescript: Option<Target>,
    javascript: Option<Target>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Schemas {
    entry: PathBuf,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    output: PathBuf,
    role: Option<String>,
    runtime_path: Option<String>,
}

impl Options {
    pub fn run(self, json: bool) -> Result<(), flat_rpc_compiler::CompilerError> {
        let mut roles = Roles {
            rust: self.rust_role,
            typescript: self.ts_role,
            javascript: self.js_role,
            javascript_output: self.js,
        };
        let mut runtime = self.rust_runtime_path;
        let mut rust = self.rust;
        let mut typescript = self.ts;
        let schema = if let Some(schema) = self.schema {
            schema
        } else {
            let path = self.config.unwrap_or_else(|| "flat-rpc.toml".into());
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let config: Config =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let base = path.parent().unwrap();
            if [&config.typescript, &config.javascript]
                .iter()
                .any(|target| target.as_ref().is_some_and(|t| t.runtime_path.is_some()))
            {
                return Err("runtime_path is only supported for Rust".into());
            }
            runtime = runtime.or_else(|| config.rust.as_ref()?.runtime_path.clone());
            for (target, output, role) in [
                (config.rust, &mut rust, &mut roles.rust),
                (config.typescript, &mut typescript, &mut roles.typescript),
                (
                    config.javascript,
                    &mut roles.javascript_output,
                    &mut roles.javascript,
                ),
            ] {
                if let Some(target) = target {
                    output.get_or_insert_with(|| base.join(target.output));
                    if role.is_none() {
                        *role = target.role.map(|value| value.parse()).transpose()?;
                    }
                }
            }
            base.join(config.schemas.entry)
        };
        let generation = Generation {
            schema,
            rust,
            typescript,
            flatc: self.flatc,
            cache_dir: self.cache_dir,
            offline: self.offline,
            check: self.check,
        };
        if self.watch {
            generation.validate_options(&roles, runtime.as_deref())?;
            watch(&generation, roles, runtime.as_deref(), json);
        } else {
            generation.generate_detailed(roles, runtime.as_deref())?;
            if json {
                report_success();
            }
        }
        Ok(())
    }
}

fn watch(generation: &Generation, roles: Roles, runtime: Option<&str>, json: bool) -> ! {
    use std::{
        collections::BTreeMap,
        thread,
        time::{Duration, Instant},
    };
    let snapshot = |paths: &[PathBuf]| {
        // Resolve the original argument each time. Retargeting an entry
        // symlink can change relative includes without changing its bytes.
        let entry = generation.schema.canonicalize().ok();
        let contents = paths
            .iter()
            .map(|path| (path.clone(), fs::read(path).ok()))
            .collect::<BTreeMap<_, _>>();
        (entry, contents)
    };
    let mut paths = vec![generation
        .schema
        .canonicalize()
        .unwrap_or_else(|_| generation.schema.clone())];
    let mut previous = snapshot(&paths);
    let mut last_error = None;
    loop {
        match generation.generate_detailed(roles.clone(), runtime) {
            Ok(inputs) => {
                paths = inputs;
                last_error = None;
                if json {
                    report_success();
                } else {
                    eprintln!("Watching for schema changes");
                }
            }
            Err(error) => {
                if last_error.as_ref() != Some(&error.message) {
                    last_error = Some(error.message.clone());
                    crate::report_error(json, error);
                }
            }
        }
        // Compare against the pre-build snapshot. Newly discovered dependencies
        // need one verification pass because they may have changed during flatc.
        let mut changed = false;
        let start = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(100));
            let current = snapshot(&paths);
            if current != previous {
                previous = current;
                changed = true;
            } else if changed || (last_error.is_some() && start.elapsed() >= Duration::from_secs(1))
            {
                // Failed compilation may hide new includes until they are created.
                break;
            }
        }
    }
}

fn report_success() {
    println!("{}", serde_json::json!({"success":true,"diagnostics":[]}));
}
