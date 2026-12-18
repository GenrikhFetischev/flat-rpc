use std::{path::PathBuf, process::Command};

#[derive(clap::Args, Debug)]
pub struct Options {
    #[arg(long)]
    previous: PathBuf,
    #[arg(long)]
    current: PathBuf,
    #[arg(long)]
    flatc: Option<PathBuf>,
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    #[arg(long)]
    offline: bool,
}

use crate::Diagnostic;
type Routes = std::collections::BTreeMap<String, flat_rpc_compiler::Signature>;
#[derive(serde::Serialize)]
pub struct Direction {
    compatible: bool,
    diagnostics: Vec<Diagnostic>,
}
#[derive(serde::Serialize)]
pub struct Report {
    pub success: bool,
    previous_to_current: Direction,
    current_to_previous: Direction,
}
impl Report {
    pub fn print(&self) {
        for (description, direction) in [
            (
                "previous caller → current responder",
                &self.previous_to_current,
            ),
            (
                "current caller → previous responder",
                &self.current_to_previous,
            ),
        ] {
            println!(
                "{description}: {}",
                if direction.compatible {
                    "compatible"
                } else {
                    "incompatible"
                }
            );
            for diagnostic in &direction.diagnostics {
                println!("  {}: {}", diagnostic.id, diagnostic.message);
            }
        }
    }
}

impl Options {
    pub fn run(self) -> Result<Report, flat_rpc_compiler::CompilerError> {
        let compiler = flat_rpc_compiler::resolve(
            self.flatc.as_deref(),
            self.cache_dir.as_deref(),
            self.offline,
        )?;
        let previous = flat_rpc_compiler::signatures(&compiler, &self.previous)?;
        let current = flat_rpc_compiler::signatures(&compiler, &self.current)?;
        // Conformance is chronological. Reversing it would reject optional additions as deletions.
        let result = Command::new(&compiler)
            .arg("--conform")
            .arg(&self.previous)
            .arg(&self.current)
            .output()
            .map_err(|e| e.to_string())?;
        let compare = |caller: &Routes, responder: &Routes| {
            let mut diagnostics = Vec::new();
            for (route, expected) in caller {
                let Some(actual) = responder.get(route) else {
                    diagnostics.push(Diagnostic::error(
                        "rpc.missing_route",
                        format!("missing route {route}"),
                    ));
                    continue;
                };
                if expected.request != actual.request || expected.response != actual.response {
                    let message = format!(
                        "signature changed for {route}: caller expects ({}) → {}, responder provides ({}) → {}",
                        expected.request, expected.response, actual.request, actual.response
                    );
                    diagnostics.push(Diagnostic::error("rpc.signature_changed", message));
                    continue;
                }
                for (kind, reader, writer) in [
                    (
                        "request",
                        &actual.request_payload,
                        &expected.request_payload,
                    ),
                    (
                        "response",
                        &expected.response_payload,
                        &actual.response_payload,
                    ),
                ] {
                    for (table, id) in reader.missing_requirements(writer) {
                        let message = format!(
                            "{route} {kind}: writer may omit required field {table} (id {id})"
                        );
                        diagnostics.push(Diagnostic::error("rpc.required_field", message));
                    }
                }
            }
            if !result.status.success() {
                let message = String::from_utf8_lossy(&result.stderr).trim().to_owned();
                diagnostics.push(Diagnostic::error("flatc.conformance", message));
            }
            Direction {
                compatible: diagnostics.is_empty(),
                diagnostics,
            }
        };
        let previous_to_current = compare(&previous, &current);
        let current_to_previous = compare(&current, &previous);
        Ok(Report {
            success: previous_to_current.compatible && current_to_previous.compatible,
            previous_to_current,
            current_to_previous,
        })
    }
}
