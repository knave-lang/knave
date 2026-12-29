mod build_plan;
mod cargo_compiler;
mod cargo_manifest;
mod cargo_report;
mod crate_lock;
mod crate_resolver;
mod directory_hash;
#[cfg(all(test, unix))]
#[path = "../../tests/ending_process/mod.rs"]
mod ending_process;
mod file_lock;
mod formatted_crate;
mod formatting;
mod git_store;
mod group_signal_relay;
mod interrupt_signal;
mod library_file;
mod process_group;
mod profile;
mod rustc_errors;
mod shared_target;
mod silence_limit;
mod stack_limit;
mod target_crate_name;
mod token_alignment;
mod user_cache;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::diagnostic::Diagnostics;
use crate::emit::EmittedCrate;
use crate::source::Span;
pub use build_plan::BuildPlan;
pub use cargo_compiler::{CargoCompiler, CargoTarget};
pub use cargo_manifest::{CargoManifest, CargoTargetKind};
pub use crate_resolver::{CrateResolver, ResolveError, ResolvedCrate};
pub use directory_hash::DirectoryHash;
pub use formatted_crate::FormattedCrate;
pub use formatting::{EmittedFormatting, FormattingError};
pub use git_store::{GitStore, StoreError};
pub use interrupt_signal::InterruptSignal;
pub use library_file::LibraryFile;
pub use profile::BuildProfile;
use rustc_errors::RustcDiagnosticMapper;

pub enum BuildError {
    Program(Diagnostics),
    Environment(String),
    Interrupted,
}

pub struct RustCompiler {
    directory: PathBuf,
    profile: BuildProfile,
    shape: &'static CrateShape,
}

struct CrateShape {
    source_file: &'static str,
    crate_type: &'static [&'static str],
}

impl RustCompiler {
    const RUSTC: &str = "rustc";
    const BINARY: CrateShape = CrateShape {
        source_file: "main.rs",
        crate_type: &[],
    };
    const LIBRARY: CrateShape = CrateShape {
        source_file: "lib.rs",
        crate_type: &["--crate-type", "lib"],
    };

    pub fn new(directory: PathBuf, profile: BuildProfile) -> Self {
        Self {
            directory,
            profile,
            shape: &Self::BINARY,
        }
    }

    pub fn library(directory: PathBuf, profile: BuildProfile) -> Self {
        Self {
            directory,
            profile,
            shape: &Self::LIBRARY,
        }
    }

    pub fn compile(
        &self,
        emitted: &EmittedCrate,
        crate_name: &str,
        output: &Path,
        entry: Span,
    ) -> Result<(), BuildError> {
        let source = self
            .write_source(emitted)
            .map_err(|error| Self::environment("write the generated Rust", &error))?;
        Self::create_output_directory(output)?;
        let result = self
            .rustc_command(crate_name, output, &source)
            .output()
            .map_err(|error| Self::environment("run rustc", &error))?;
        if result.status.success() {
            return Ok(());
        }
        if InterruptSignal::stopped(result.status) {
            return Err(BuildError::Interrupted);
        }
        let stderr = String::from_utf8_lossy(&result.stderr);
        Err(BuildError::Program(
            RustcDiagnosticMapper::new(emitted, entry).map(&stderr),
        ))
    }

    fn rustc_command(&self, crate_name: &str, output: &Path, source: &Path) -> Command {
        let mut command = Command::new(Self::RUSTC);
        command
            .args([
                "--edition",
                BuildPlan::EDITION,
                "--crate-name",
                crate_name,
                "--error-format=json",
            ])
            .args(self.shape.crate_type)
            .args(BuildPlan::new(self.profile).lint_flags())
            .arg("-o")
            .arg(output)
            .arg(source)
            .args(BuildPlan::new(self.profile).rustc_flags());
        command
    }

    fn write_source(&self, emitted: &EmittedCrate) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.directory)?;
        let source = self.directory.join(self.shape.source_file);
        fs::write(&source, &emitted.code)?;
        Ok(source)
    }

    fn create_output_directory(output: &Path) -> Result<(), BuildError> {
        let Some(directory) = output.parent() else {
            return Ok(());
        };
        fs::create_dir_all(directory).map_err(|error| {
            Self::environment(&format!("create `{}`", directory.display()), &error)
        })
    }

    fn environment(action: &str, error: &io::Error) -> BuildError {
        BuildError::Environment(format!("cannot {action}: {error}"))
    }
}
