use flat_rpc_compiler::Generation;
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(clap::Args, Debug)]
pub struct Options {
    /// Source schema or precompiled BFBS. Omit to use flat-rpc.toml.
    schema: Option<PathBuf>,
    #[arg(long, conflicts_with = "schema")]
    config: Option<PathBuf>,
    /// Rust adapter file or output directory.
    #[arg(long, requires = "schema")]
    rust: Option<PathBuf>,
    /// TypeScript adapter file or output directory.
    #[arg(long, requires = "schema")]
    ts: Option<PathBuf>,
    #[arg(long)]
    flatc: Option<PathBuf>,
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    #[arg(long)]
    offline: bool,
    /// Report missing or changed bindings without writing outputs or downloading flatc.
    #[arg(long)]
    check: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schemas: Schemas,
    rust: Option<Target>,
    typescript: Option<Target>,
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
}

impl Options {
    pub fn run(self) -> Result<(), String> {
        let (schema, rust, typescript) = if let Some(schema) = self.schema {
            (schema, self.rust, self.ts)
        } else {
            let path = self.config.unwrap_or_else(|| "flat-rpc.toml".into());
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let config: Config =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let base = path.parent().unwrap();
            let output = |t: Target| base.join(t.output);
            (
                base.join(config.schemas.entry),
                config.rust.map(output),
                config.typescript.map(output),
            )
        };
        Generation {
            schema,
            rust,
            typescript,
            flatc: self.flatc,
            cache_dir: self.cache_dir,
            offline: self.offline,
            check: self.check,
        }
        .generate()?;
        Ok(())
    }
}
