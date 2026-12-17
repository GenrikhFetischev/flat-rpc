mod generate;

use clap::Parser;

/// Generate typed RPC bindings from FlatBuffers schemas.
#[derive(Parser, Debug)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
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

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Generate(options) => options.run(),
        Command::Flatc {
            flatc,
            offline,
            cache_dir,
        } => flat_rpc_compiler::resolve(flatc.as_deref(), cache_dir.as_deref(), offline)
            .map(|path| println!("{}", path.display())),
    };
    if let Err(message) = result {
        eprintln!("flat-rpc: {message}");
        std::process::exit(1);
    }
}
