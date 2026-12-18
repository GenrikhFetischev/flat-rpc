//! Generate Rust payloads and an RPC adapter in Cargo's OUT_DIR.
pub use flat_rpc_compiler::Role;
use flat_rpc_compiler::{Generation, Roles};
use std::{
    env,
    path::{Path, PathBuf},
};

/// Compile an entry schema and tell Cargo about its transitive includes.
/// Use the CLI to populate the compiler cache before an offline build.
pub fn generate(schema: impl AsRef<Path>) -> Result<(), String> {
    configure().generate(schema)
}

pub struct Builder {
    role: Option<Role>,
    runtime: Option<String>,
}

/// Configure Rust generation. Omitting the role keeps the server default.
pub fn configure() -> Builder {
    Builder {
        role: None,
        runtime: None,
    }
}

impl Builder {
    pub fn runtime_path(mut self, path: impl Into<String>) -> Self {
        self.runtime = Some(path.into());
        self
    }
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Generate rpc.rs and payload bindings under Cargo's OUT_DIR.
    pub fn generate(self, schema: impl AsRef<Path>) -> Result<(), String> {
        let output = env::var_os("OUT_DIR").ok_or("flat-rpc-build requires Cargo OUT_DIR")?;
        for variable in ["FLATC", "PATH", "CARGO_NET_OFFLINE"] {
            println!("cargo:rerun-if-env-changed={variable}");
        }
        let inputs = Generation {
            schema: schema.as_ref().to_owned(),
            rust: Some(PathBuf::from(output).join("rpc.rs")),
            ..Generation::default()
        }
        .generate_with_runtime(
            Roles {
                rust: self.role,
                ..Default::default()
            },
            self.runtime.as_deref(),
        )?;
        for input in inputs {
            println!("cargo:rerun-if-changed={}", input.display());
        }
        Ok(())
    }
}
