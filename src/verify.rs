use flat_rpc_compiler::CompilerError;
use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

enum Language {
    Rust,
    Typescript,
}

impl Language {
    fn detect(bin: &str) -> Result<Self, String> {
        match (
            Path::new(&format!("src/bin/{bin}.rs")).is_file(),
            Path::new(&format!("{bin}.ts")).is_file(),
        ) {
            (true, false) => Ok(Self::Rust),
            (false, true) => Ok(Self::Typescript),
            _ => Err(format!("Expected one {bin} entry point from flat-rpc init")),
        }
    }

    fn command(&self, bin: &str) -> Command {
        match self {
            Self::Rust => Command::new(format!(
                "target/debug/{bin}{}",
                std::env::consts::EXE_SUFFIX
            )),
            Self::Typescript => {
                let mut node = Command::new("node");
                node.arg(format!("dist/{bin}.js"));
                node
            }
        }
    }
}

pub fn run(json: bool) -> Result<(), CompilerError> {
    let memory = Path::new("src/bin/memory.rs").is_file() || Path::new("memory.ts").is_file();
    let bin = if memory { "memory" } else { "caller" };
    let caller = Language::detect(bin)?;
    let responder = if memory {
        None
    } else {
        Some(Language::detect("responder")?)
    };

    crate::generate::Options::default().run(false)?;
    if matches!(caller, Language::Rust) || matches!(responder, Some(Language::Rust)) {
        build(Command::new("cargo").args(["build", "--target-dir", "target"]))?;
    }
    if matches!(caller, Language::Typescript) || matches!(responder, Some(Language::Typescript)) {
        let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
        build(Command::new(npm).args(["install", "--install-links"]))?;
        let mut tsc = Command::new("node");
        tsc.args([
            "node_modules/typescript/bin/tsc",
            "--strict",
            "--types",
            "node",
            "--module",
            "nodenext",
            "--outDir",
            "dist",
        ]);
        for entry in fs::read_dir(".").map_err(|e| format!("Reading scaffold: {e}"))? {
            let entry = entry.map_err(|e| format!("Reading scaffold: {e}"))?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "ts")
                && !entry.file_name().to_string_lossy().starts_with('.')
                && path.is_file()
            {
                tsc.arg(path);
            }
        }
        build(&mut tsc)?;
    }

    let mut call = caller.command(bin);
    if json {
        call.stdout(io::stderr());
    }
    // Keep the responder alive until the caller finishes, including on early errors.
    let _host = if let Some(language) = responder {
        let mut host = Process::start(language.command("responder").stdout(Stdio::piped()))?;
        call.arg(host.address()?);
        Some(host)
    } else {
        None
    };
    Process::start(&mut call)?.wait(Duration::from_secs(15))?;
    Ok(())
}

fn build(cmd: &mut Command) -> Result<(), String> {
    let status = cmd
        .stdout(io::stderr())
        .status()
        .map_err(|e| format!("{cmd:?}: {e}"))?;
    if !status.success() {
        return Err(format!("{cmd:?}: {status}"));
    }
    Ok(())
}

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Process {
    fn start(cmd: &mut Command) -> Result<Self, String> {
        cmd.spawn().map(Self).map_err(|e| format!("{cmd:?}: {e}"))
    }

    fn address(&mut self) -> Result<String, String> {
        let stdout = self.0.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let address = reader
                .read_line(&mut line)
                .map(|bytes| (bytes > 0).then(|| line.trim().to_owned()));
            let _ = tx.send(address);
            // Keep stdout open and prevent later output from blocking the responder.
            let _ = io::copy(&mut reader, &mut io::sink());
        });
        let url = rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "Responder startup timed out")?
            .map_err(|e| format!("Reading responder address: {e}"))?
            .ok_or("Responder exited before reporting its address")?;
        if !url
            .strip_prefix("ws://127.0.0.1:")
            .is_some_and(|port| port.parse::<u16>().is_ok_and(|n| n != 0))
        {
            return Err(format!("Invalid responder address: {url}"));
        }
        Ok(url)
    }

    fn wait(&mut self, timeout: Duration) -> Result<(), String> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().map_err(|e| e.to_string())? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!("Echo caller: {status}"))
                };
            }
            if start.elapsed() >= timeout {
                return Err("Echo caller timed out".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
