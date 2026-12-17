extern crate core;

mod binary_schema;
mod parser;
mod ir;
mod codegen_rs;
mod typechecker;
mod codegen_ts;

use std::fs;
use clap::Parser;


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
#[command(author, version, about)]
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
  if let Err(message) = run(Args::parse()) {
    eprintln!("flat-rpc: {message}");
    std::process::exit(1);
  }
}

fn run(Args { input_file, output_file, side, lang }: Args) -> Result<(), String> {
  let rust = match (side, lang) {
    (Side::Server, Lang::Rust) => true,
    (Side::Client, Lang::Ts) => false,
    _ => return Err("supported targets are server/rust and client/ts".into()),
  };
  let input = fs::read(&input_file).map_err(|e| format!("{input_file}: {e}"))?;
  let generated_code = if input_file.ends_with(".bfbs") {
    binary_schema::generate(&input, rust)?
  } else {
    let source = std::str::from_utf8(&input).map_err(|e| e.to_string())?;
    let statements = parse_fbs_schema(source)?;
    if let Some(errors) = type_check(&statements) {
      return Err(errors);
    }
    if rust { generate_rust_server_side_code(&statements) }
    else { generate_ts_client_side_code(&statements) }
  };
  if let Some(path) = output_file {
    fs::write(&path, generated_code).map_err(|e| format!("{path}: {e}"))?;
  } else {
    println!("{generated_code}");
  }
  Ok(())
}
