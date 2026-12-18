use clap::ValueEnum;
use flat_rpc_compiler::Role;
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Debug, clap::Args)]
pub struct Options {
    /// New directory to create.
    directory: PathBuf,
    /// Resolve runtimes from a built flat-rpc checkout.
    #[arg(long)]
    local_runtime: Option<PathBuf>,
    #[arg(long)]
    caller: Option<Language>,
    #[arg(long)]
    responder: Option<Language>,
    #[arg(long)]
    transport: Option<Transport>,
}
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq)]
enum Language {
    Rust,
    #[value(alias = "js", alias = "javascript", alias = "ts")]
    Typescript,
}
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq)]
enum Transport {
    Websocket,
    InMemory,
}

fn choose<T: ValueEnum>(value: Option<T>, prompt: &str, json: bool) -> Result<T, String> {
    if let Some(value) = value {
        return Ok(value);
    }
    if json {
        return Err(format!("Missing {prompt}"));
    }
    eprint!("{prompt}: ");
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    T::from_str(line.trim(), true)
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Client => "client",
        Role::Server => "server",
        Role::Both => "both",
    }
}

impl Options {
    pub fn run(self, json: bool) -> Result<(), String> {
        let caller = choose(self.caller, "Caller (rust/typescript)", json)?;
        let responder = choose(self.responder, "Responder (rust/typescript)", json)?;
        let prompt = if caller == responder {
            "Transport (websocket/in-memory)"
        } else {
            "Transport (websocket)"
        };
        let transport = choose(self.transport, prompt, json)?;
        let dir = self.directory;
        let mut config = String::from("[schemas]\nentry = \"schema.fbs\"\n");
        let mut verify=String::from("from subprocess import PIPE, Popen, run\n\nrun(['flat-rpc', 'generate'], check=True)\n");
        let local = self
            .local_runtime
            .map(fs::canonicalize)
            .transpose()
            .map_err(|e| format!("local runtime: {e}"))?;
        let memory = transport == Transport::InMemory;
        if memory && caller != responder {
            return Err("In-memory requires the same language for both roles".into());
        }
        let role = |language| match (caller == language, responder == language) {
            (true, true) => Some(Role::Both),
            (true, false) => Some(Role::Client),
            (false, true) => Some(Role::Server),
            _ => None,
        };
        let mut files = vec![(
            "schema.fbs",
            include_str!("templates/schema.fbs").to_owned(),
        )];
        let version = env!("CARGO_PKG_VERSION");
        if let Some(role) = role(Language::Rust) {
            config.push_str(&format!(
                "[rust]\noutput = \"src/bindings\"\nrole = \"{}\"\n",
                role_name(role)
            ));
            let runtime = if let Some(repo) = &local {
                let path = repo.join("crates/flat-rpc");
                if !path.join("Cargo.toml").is_file() {
                    return Err(format!("Missing {}", path.display()));
                }
                format!("path = {}", serde_json::json!(path))
            } else {
                format!("version = \"={version}\"")
            };
            let features = match (memory, role) {
                (true, _) => r#""in-memory""#,
                (false, Role::Both) => r#""websocket", "server", "client""#,
                (false, Role::Client) => r#""websocket", "client""#,
                (false, Role::Server) => r#""websocket", "server""#,
            };
            files.push((
                "Cargo.toml",
                include_str!("templates/Cargo.toml.in")
                    .replace("@FEATURES@", features)
                    .replace("@RUNTIME@", &runtime),
            ));
            let mut library = include_str!("templates/lib.rs").to_owned();
            if caller == Language::Rust {
                library.push_str(include_str!("templates/call.rs"));
                if !memory {
                    files.push((
                        "src/bin/caller.rs",
                        include_str!("templates/caller.rs").into(),
                    ))
                }
            }
            if responder == Language::Rust {
                library.push_str(include_str!("templates/service.rs"));
                if !memory {
                    files.push((
                        "src/bin/responder.rs",
                        include_str!("templates/responder.rs").into(),
                    ))
                }
            }
            files.push(("src/lib.rs", library));
            if memory {
                files.push((
                    "src/bin/memory.rs",
                    include_str!("templates/memory.rs").into(),
                ))
            }
            verify.push_str("run(['cargo', 'build', '--target-dir', 'target'], check=True)\n");
        }
        if let Some(role) = role(Language::Typescript) {
            config.push_str(&format!(
                "[typescript]\noutput = \"bindings\"\nrole = \"{}\"\n",
                role_name(role)
            ));
            let runtime = if let Some(repo) = &local {
                let path = repo.join("packages/flat-rpc");
                if !path.join("dist/client.js").is_file() {
                    return Err(format!("Build {} first", path.display()));
                }
                format!("file:{}", path.display())
            } else {
                version.into()
            };
            files.push((
                "package.json",
                include_str!("templates/package.json.in")
                    .replace("@RUNTIME@", &serde_json::json!(runtime).to_string()),
            ));
            if memory {
                files.push((
                    "memory.ts",
                    concat!(
                        include_str!("templates/memory.ts"),
                        include_str!("templates/call.ts")
                    )
                    .into(),
                ))
            } else {
                if caller == Language::Typescript {
                    files.push((
                        "caller.ts",
                        concat!(
                            include_str!("templates/caller.ts"),
                            include_str!("templates/call.ts")
                        )
                        .into(),
                    ))
                }
                if responder == Language::Typescript {
                    files.push((
                        "responder.ts",
                        include_str!("templates/responder.ts").into(),
                    ))
                }
            }
            verify.push_str(include_str!("templates/typescript.py"));
        }
        let command = |language, bin: &str| match language {
            Language::Rust => format!("['target/debug/{bin}']"),
            Language::Typescript => format!("['node', 'dist/{bin}.js']"),
        };
        if memory {
            verify.push_str(&format!(
                "run({}, check=True, timeout=15)\n",
                command(caller, "memory")
            ))
        } else {
            verify.push_str(&format!(
                "caller = {}\nresponder = {}\n",
                command(caller, "caller"),
                command(responder, "responder")
            ));
            verify.push_str(include_str!("templates/websocket.py"));
        }
        files.push(("flat-rpc.toml", config));
        files.push(("verify.py", verify));
        fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (name, content) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::File::create_new(&path))
                .and_then(|mut file| file.write_all(content.as_bytes()))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if json {
            println!(
                "{}",
                serde_json::json!({"success":true,"directory":dir,"verify":"python3 verify.py","diagnostics":[]})
            )
        } else {
            println!("Run python3 verify.py inside {}", dir.display())
        }
        Ok(())
    }
}
