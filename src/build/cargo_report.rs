use std::path::{Path, PathBuf};

use serde_json::Value;

use super::BuildError;
use super::cargo_manifest::CargoManifest;
use super::library_file::LibraryFile;
use super::rustc_errors::RustcDiagnosticMapper;
use super::shared_target::{ReportedUnits, UnitCollector};
use crate::emit::EmittedCrate;
use crate::source::Span;

pub struct CargoReport<'m> {
    manifest: &'m CargoManifest<'m>,
    crates: UnitCollector<'m>,
    program_messages: Vec<String>,
    dependency_errors: Vec<String>,
    built: Option<PathBuf>,
}

impl<'m> CargoReport<'m> {
    const COMPILER_MESSAGE: &'static str = "compiler-message";
    const COMPILER_ARTIFACT: &'static str = "compiler-artifact";
    const BUILD_SCRIPT_EXECUTED: &'static str = "build-script-executed";
    const ERROR_LEVEL: &'static str = "error";

    pub fn read(
        stdout: &str,
        manifest: &'m CargoManifest<'m>,
        shared_root: Option<&'m Path>,
    ) -> Self {
        let mut report = Self {
            manifest,
            crates: UnitCollector::new(shared_root),
            program_messages: Vec::new(),
            dependency_errors: Vec::new(),
            built: None,
        };
        stdout
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .for_each(|record| report.add(&record));
        report
    }

    pub fn built(&self) -> Option<&Path> {
        self.built.as_deref()
    }

    pub fn units(&self) -> &ReportedUnits {
        self.crates.units()
    }

    fn add(&mut self, record: &Value) {
        match record["reason"].as_str() {
            Some(Self::COMPILER_MESSAGE) => self.add_message(record),
            Some(Self::COMPILER_ARTIFACT) => self.add_artifact(record),
            Some(Self::BUILD_SCRIPT_EXECUTED) => self.crates.add_build_script_run(record),
            _ => {}
        }
    }

    fn add_message(&mut self, record: &Value) {
        let message = &record["message"];
        if self.is_program(record) {
            return self.program_messages.push(message.to_string());
        }
        if message["level"].as_str() == Some(Self::ERROR_LEVEL) {
            let rendered = message["rendered"].as_str().unwrap_or_default();
            let crate_name = record["target"]["name"].as_str().unwrap_or_default();
            self.dependency_errors
                .push(format!("crate `{crate_name}` failed to build:\n{rendered}"));
        }
    }

    fn add_artifact(&mut self, record: &Value) {
        if !self.is_program(record) {
            self.crates.add_crate(record);
        }
        if let Some(built) = self.built_file(record) {
            self.built = Some(built);
        }
    }

    fn built_file(&self, record: &Value) -> Option<PathBuf> {
        let executable = record["executable"].as_str().map(PathBuf::from);
        executable.or_else(|| Self::library_file(record).filter(|_| self.is_program(record)))
    }

    fn library_file(record: &Value) -> Option<PathBuf> {
        record["filenames"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .find(|file| {
                file.extension()
                    .is_some_and(|extension| extension == LibraryFile::EXTENSION)
            })
    }

    fn is_program(&self, record: &Value) -> bool {
        record["target"]["name"]
            .as_str()
            .is_some_and(|name| self.manifest.names_target(name))
    }

    pub fn failure(&self, emitted: &EmittedCrate, entry: Span, stderr: &[u8]) -> BuildError {
        let program_errors =
            RustcDiagnosticMapper::new(emitted, entry).errors_of(&self.program_messages);
        if program_errors.has_errors() {
            return BuildError::Program(program_errors);
        }
        if !self.dependency_errors.is_empty() {
            return BuildError::Environment(self.dependency_errors.join("\n"));
        }
        BuildError::Environment(String::from_utf8_lossy(stderr).trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::CargoReport;
    use crate::build::{CargoManifest, CargoTargetKind};

    #[test]
    fn a_report_names_the_built_program_and_no_unit_of_it() {
        let program = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/app#knave-program@0.1.0","target":{"name":"app-11111111"},"filenames":["/target/debug/deps/app_11111111-aaaaaaaaaaaaaaaa"],"executable":"/target/debug/app-11111111"}"#;
        let library = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["/target/debug/deps/libanswer-bbbbbbbbbbbbbbbb.rlib"],"executable":null}"#;
        let script_run = r#"{"reason":"build-script-executed","package_id":"path+file:///work/answer#0.1.0","out_dir":"/target/debug/build/answer-cccccccccccccccc/out"}"#;
        let manifest =
            CargoManifest::new(CargoTargetKind::Bin, "app-11111111".to_string(), &[], &[]);
        let lines = [program, library, script_run].join("\n");
        let report = CargoReport::read(&lines, &manifest, Some(Path::new("/target")));
        assert_eq!(
            report.built(),
            Some(Path::new("/target/debug/app-11111111"))
        );
        assert_eq!(
            report.units().hashed.other,
            ["bbbbbbbbbbbbbbbb", "cccccccccccccccc"]
                .map(String::from)
                .into()
        );
    }
}
