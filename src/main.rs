mod compatibility;
mod generate;
mod init;
mod verify;

use clap::Parser;

/// Generate typed RPC bindings from FlatBuffers schemas.
#[derive(Parser, Debug)]
#[command(version)]
struct Cli {
    /// Emit a machine-readable report on stdout.
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true, value_enum, conflicts_with = "json")]
    format: Option<Format>,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::ValueEnum, Clone, Debug)]
enum Format {
    Human,
    Json,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// Scaffold a runnable Echo application.
    Init(init::Options),
    /// Build and run the Echo application created by flat-rpc init.
    Verify,
    /// Check schema evolution in both upgrade directions.
    CheckCompatibility(compatibility::Options),
    /// Generate Rust and TypeScript bindings from a schema or flat-rpc.toml.
    Generate(generate::Options),
    /// Print the absolute path of a compatible FlatBuffers compiler.
    Flatc {
        /// Require this executable instead of FLATC or automatic discovery.
        #[arg(long)]
        flatc: Option<std::path::PathBuf>,
        /// Use only locally available compilers.
        #[arg(long)]
        offline: bool,
        /// Override the per-user compiler cache.
        #[arg(long)]
        cache_dir: Option<std::path::PathBuf>,
    },
}

#[derive(serde::Serialize)]
struct Diagnostic {
    id: &'static str,
    severity: &'static str,
    message: String,
    #[serde(flatten)]
    location: Option<Location>,
}
#[derive(serde::Serialize)]
struct Location {
    file: String,
    line: u32,
    column: u32,
}
impl Location {
    fn parse(line: &str) -> Option<Self> {
        let (prefix, _) = line.split_once(": error:")?;
        let (prefix, column) = prefix.rsplit_once(':')?;
        let (file, line) = prefix.rsplit_once(':')?;
        Some(Self {
            file: file.trim().into(),
            line: line.trim().parse().ok()?,
            column: column.trim().parse().ok()?,
        })
    }
}
impl Diagnostic {
    fn error(id: &'static str, message: String) -> Self {
        let location = message.lines().find_map(Location::parse);
        Self {
            id,
            severity: "error",
            message,
            location,
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let json = cli.json || matches!(cli.format, Some(Format::Json));
    let result = match cli.command {
        Command::Init(options) => options.run(json).map_err(Into::into),
        Command::Verify => verify::run(json).map(|()| {
            if json {
                println!("{}", serde_json::json!({"success":true,"diagnostics":[]}));
            }
        }),
        Command::CheckCompatibility(options) => options.run().map(|report| {
            if json {
                println!("{}", serde_json::to_string(&report).unwrap());
            } else {
                report.print();
            }
            if !report.success {
                std::process::exit(1);
            }
        }),
        Command::Generate(options) => options.run(json),
        Command::Flatc {
            flatc,
            offline,
            cache_dir,
        } => flat_rpc_compiler::resolve(flatc.as_deref(), cache_dir.as_deref(), offline)
            .map_err(flat_rpc_compiler::CompilerError::from)
            .map(|path| {
                if json {
                    let path = path.display().to_string();
                    println!(
                        "{}",
                        serde_json::json!({"success":true,"path":path,"diagnostics":[]})
                    );
                } else {
                    println!("{}", path.display());
                }
            }),
    };
    if let Err(error) = result {
        report_error(json, error);
        std::process::exit(1);
    }
}
fn report_error(
    json: bool,
    flat_rpc_compiler::CompilerError { id, message }: flat_rpc_compiler::CompilerError,
) {
    if json {
        println!(
            "{}",
            serde_json::json!({"success":false,"diagnostics":[Diagnostic::error(id,message)]})
        );
    } else {
        eprintln!("flat-rpc: {message}");
    }
}
