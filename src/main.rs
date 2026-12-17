extern crate core;

mod generate;
mod parser;
mod ir;
mod codegen_rs;
mod typechecker;
mod codegen_ts;

use std::fs;
use clap::Parser;
use flat_rpc_compiler::Language;


use crate::codegen_rs::generate_rust_server_side_code;
use crate::codegen_ts::generate_ts_client_side_code;
use crate::parser::parse_fbs_schema;
use crate::typechecker::type_check;


#[derive(clap::ValueEnum, Debug, Clone)]
enum Side {
  Client,
  Server,
}

#[derive(clap::ValueEnum, Debug, Clone)]
enum Lang {
  Rust,
  Ts,
}

#[derive(Parser, Debug)]
#[command(author, version, about, subcommand_negates_reqs = true, args_conflicts_with_subcommands = true)]
struct Cli {
  #[command(subcommand)]
  command: Option<Command>,
  #[command(flatten)]
  generation: Option<Args>,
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

#[derive(clap::Args, Debug)]
struct Args {
  #[arg(short, long)]
  input_file: String,
  #[arg(short, long)]
  output_file: Option<String>,
  #[arg(short, long, value_enum)]
  side: Side,
  #[arg(short, long, value_enum)]
  lang: Lang,
}


fn main() {
  let cli = Cli::parse();
  let result = match cli.command {
    Some(Command::Generate(options)) => options.run(),
    Some(Command::Flatc { flatc, offline, cache_dir }) => {
      flat_rpc_compiler::resolve(flatc.as_deref(), cache_dir.as_deref(), offline)
        .map(|path| println!("{}", path.display()))
    }
    None => run(cli.generation.expect("required generation options")),
  };
  if let Err(message) = result {
    eprintln!("flat-rpc: {message}");
    std::process::exit(1);
  }
}

fn run(Args { input_file, output_file, side, lang }: Args) -> Result<(), String> {
  let language = match (side, lang) {
    (Side::Server, Lang::Rust) => Language::Rust,
    (Side::Client, Lang::Ts) => Language::TypeScript,
    _ => return Err("supported targets are server/rust and client/ts".into()),
  };
  let input = fs::read(&input_file).map_err(|e| format!("{input_file}: {e}"))?;
  let generated_code = if input_file.ends_with(".bfbs") {
    flat_rpc_compiler::generate_adapter(&input, language)?
  } else {
    let source = std::str::from_utf8(&input).map_err(|e| e.to_string())?;
    let statements = parse_fbs_schema(source)?;
    if let Some(errors) = type_check(&statements) {
      return Err(errors);
    }
    if language == Language::Rust { generate_rust_server_side_code(&statements) }
    else { generate_ts_client_side_code(&statements) }
  };
  if let Some(path) = output_file {
    fs::write(&path, generated_code).map_err(|e| format!("{path}: {e}"))?;
  } else {
    println!("{generated_code}");
  }
  Ok(())
}
