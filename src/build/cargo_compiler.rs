use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::Value;

use super::BuildError;
use super::build_plan::BuildPlan;
use super::cargo_manifest::CargoManifest;
use super::crate_lock::CrateLock;
use super::interrupt_signal::InterruptSignal;
use super::library_file::LibraryFile;
use super::rustc_errors::RustcDiagnosticMapper;
use super::shared_target::{OutputName, ProgramRecord, ReportedUnits, SharedTarget, UnhashedCrate};
use super::user_cache::UserCache;
use crate::emit::EmittedCrate;
use crate::source::Span;

pub struct CargoCompiler<'w> {
    shared_target: Option<SharedTarget>,
    plan: BuildPlan,
    waiting: &'w dyn Fn(&str),
}

pub struct CargoTarget<'t> {
    pub manifest: CargoManifest<'t>,
    pub directory: PathBuf,
    pub lock_file: PathBuf,
    pub output: PathBuf,
}

struct CargoReport<'m> {
    shared_root: Option<&'m Path>,
    manifest: &'m CargoManifest<'m>,
    program_messages: Vec<String>,
    dependency_errors: Vec<String>,
    hashed_units: BTreeSet<String>,
    compile_counts: BTreeMap<UnhashedCrate, usize>,
    path_packages: BTreeSet<String>,
    built: Option<PathBuf>,
}

impl<'w> CargoCompiler<'w> {
    const CARGO: &'static str = "cargo";
    const TARGET_VARIABLE: &'static str = "CARGO_TARGET_DIR";
    const INCREMENTAL_VARIABLE: &'static str = "CARGO_INCREMENTAL";
    const USER_TARGET_VARIABLES: [&'static str; 2] = ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"];
    const TARGET_DIRECTORY: &'static str = "target";
    const TARGET_LOCKS: [&'static str; 2] = [
        "Blocking waiting for file lock on build directory",
        "Blocking waiting for file lock on artifact directory",
    ];
    const OWN_TARGET: &'static str = "Cargo's target directory";
    const RECORD_USE: &'static str = "record what the build uses in the shared target directory";
    const CARGO_USE: &'static str = "run cargo, which builds a project with crate dependencies";
    const MANIFEST: &'static str = "Cargo.toml";
    const LOCK_FILE: &'static str = "Cargo.lock";
    const COMPILER_MESSAGE: &'static str = "compiler-message";
    const COMPILER_ARTIFACT: &'static str = "compiler-artifact";
    const BUILD_SCRIPT_EXECUTED: &'static str = "build-script-executed";
    const ERROR_LEVEL: &'static str = "error";

    pub fn new(shared_target: Option<PathBuf>, plan: BuildPlan, waiting: &'w dyn Fn(&str)) -> Self {
        Self {
            shared_target: shared_target.map(SharedTarget::new),
            plan,
            waiting,
        }
    }

    pub fn compile(
        &self,
        emitted: &EmittedCrate,
        target: &CargoTarget<'_>,
        entry: Span,
    ) -> Result<(), BuildError> {
        self.remove_unused_output(target);
        let result = self.compile_alone(emitted, target, entry);
        if !matches!(result, Err(BuildError::Interrupted)) {
            self.remove_unused_output(target);
        }
        result
    }

    fn compile_alone(
        &self,
        emitted: &EmittedCrate,
        target: &CargoTarget<'_>,
        entry: Span,
    ) -> Result<(), BuildError> {
        let _lock = self.lock_crate(&target.directory)?;
        let record = self.start_record(target)?;
        self.write_crate(emitted, target)
            .map_err(|error| Self::environment("write the generated crate", &error))?;
        let output = self.run_cargo(target)?;
        let shared_root = self.shared_target.as_ref().map(SharedTarget::root);
        let report = CargoReport::read(
            &String::from_utf8_lossy(&output.stdout),
            &target.manifest,
            shared_root,
        );
        self.finish_record(record, &report);
        if InterruptSignal::stopped(output.status) {
            return Err(BuildError::Interrupted);
        }
        match (&report.built, output.status.success()) {
            (Some(built), true) => self.finish(built, target),
            _ => Err(report.failure(emitted, entry, &output.stderr)),
        }
    }

    fn remove_unused_output(&self, target: &CargoTarget<'_>) {
        if let Some(shared) = &self.shared_target {
            shared.remove_unused_output(
                self.plan.cargo_profile_directory(),
                target.manifest.target_name(),
            );
        }
    }

    fn start_record(&self, target: &CargoTarget<'_>) -> Result<Option<ProgramRecord>, BuildError> {
        self.shared_target
            .as_ref()
            .map(|shared| {
                shared.start_record(
                    self.plan.cargo_profile_directory(),
                    target.manifest.target_name(),
                    &target.directory,
                )
            })
            .transpose()
            .map_err(|error| Self::environment(Self::RECORD_USE, &error))
    }

    fn finish_record(&self, record: Option<ProgramRecord>, report: &CargoReport<'_>) {
        if let Some((shared, record)) = self.shared_target.as_ref().zip(record) {
            shared
                .finish_record(record, &report.reported_units(), report.built.as_deref())
                .ok();
        }
    }

    fn lock_crate(&self, directory: &Path) -> Result<CrateLock, BuildError> {
        let waiting = || (self.waiting)(&format!("`{}`", directory.display()));
        CrateLock::acquire(directory, waiting)
            .map_err(|error| Self::environment("lock the generated crate", &error))
    }

    fn write_crate(&self, emitted: &EmittedCrate, target: &CargoTarget<'_>) -> io::Result<()> {
        let source = target.directory.join(target.manifest.source_path());
        fs::create_dir_all(source.parent().unwrap_or(&target.directory))?;
        Self::write_if_changed(
            &target.directory.join(Self::MANIFEST),
            &target.manifest.render(&self.plan),
        )?;
        Self::write_if_changed(&source, &emitted.code)?;
        if target.lock_file.is_file() {
            fs::copy(&target.lock_file, target.directory.join(Self::LOCK_FILE))?;
        }
        Ok(())
    }

    fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
        if fs::read_to_string(path).is_ok_and(|written| written == text) {
            return Ok(());
        }
        fs::write(path, text)
    }

    fn run_cargo(&self, target: &CargoTarget<'_>) -> Result<Output, BuildError> {
        let mut command = Command::new(Self::CARGO);
        command
            .arg("rustc")
            .args(target.manifest.target_arguments())
            .arg("--message-format=json")
            .args(self.plan.cargo_flags())
            .arg("--")
            .args(self.plan.lint_flags())
            .current_dir(&target.directory)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(shared) = &self.shared_target {
            self.keep_program_data_apart(&mut command, shared);
        }
        self.watched(&mut command)
            .map_err(|error| Self::environment(Self::CARGO_USE, &error))
    }

    fn keep_program_data_apart(&self, command: &mut Command, shared: &SharedTarget) {
        let user_choice = env::var_os(Self::INCREMENTAL_VARIABLE);
        command
            .args(self.plan.incremental_flags(user_choice.as_deref()))
            .env(Self::TARGET_VARIABLE, shared.root());
    }

    fn watched(&self, command: &mut Command) -> io::Result<Output> {
        let mut child = command.spawn()?;
        let mut stdout = child
            .stdout
            .take()
            .expect("cargo's standard output is piped");
        let reader = thread::spawn(move || {
            let mut text = Vec::new();
            stdout.read_to_end(&mut text).map(|_| text)
        });
        let stderr = child
            .stderr
            .take()
            .expect("cargo's standard error is piped");
        let mut stderr_text = Vec::new();
        for line in BufReader::new(stderr).lines() {
            let line = line?;
            if Self::TARGET_LOCKS.iter().any(|lock| line.contains(lock)) {
                (self.waiting)(&self.target_name());
            }
            stderr_text.extend_from_slice(line.as_bytes());
            stderr_text.push(b'\n');
        }
        let status = child.wait()?;
        let stdout_text = reader
            .join()
            .expect("the reader of cargo's output does not panic")?;
        Ok(Output {
            status,
            stdout: stdout_text,
            stderr: stderr_text,
        })
    }

    fn target_name(&self) -> String {
        self.shared_target.as_ref().map_or_else(
            || Self::OWN_TARGET.to_string(),
            |shared| format!("`{}`", shared.root().display()),
        )
    }

    pub fn shared_target() -> Option<PathBuf> {
        let user_target = Self::USER_TARGET_VARIABLES
            .iter()
            .any(|name| UserCache::variable_path(name).is_some());
        Self::target_for(user_target, UserCache::directory())
    }

    fn target_for(user_target_set: bool, cache: Option<PathBuf>) -> Option<PathBuf> {
        if user_target_set {
            return None;
        }
        cache.map(|cache| cache.join(Self::TARGET_DIRECTORY))
    }

    fn finish(&self, built: &Path, target: &CargoTarget<'_>) -> Result<(), BuildError> {
        if let Some(directory) = target.output.parent() {
            fs::create_dir_all(directory)
                .map_err(|error| Self::environment("create the output directory", &error))?;
        }
        fs::copy(built, &target.output)
            .map_err(|error| Self::environment("copy the built program", &error))?;
        fs::copy(target.directory.join(Self::LOCK_FILE), &target.lock_file)
            .map_err(|error| Self::environment("copy `Cargo.lock` back", &error))?;
        Ok(())
    }

    fn environment(action: &str, error: &io::Error) -> BuildError {
        BuildError::Environment(format!("cannot {action}: {error}"))
    }
}

impl<'m> CargoReport<'m> {
    const PATH_PACKAGE_PREFIX: &'static str = "path+";

    fn read(stdout: &str, manifest: &'m CargoManifest<'m>, shared_root: Option<&'m Path>) -> Self {
        let mut report = Self {
            shared_root,
            manifest,
            program_messages: Vec::new(),
            dependency_errors: Vec::new(),
            hashed_units: BTreeSet::new(),
            compile_counts: BTreeMap::new(),
            path_packages: BTreeSet::new(),
            built: None,
        };
        stdout
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .for_each(|record| report.add(&record));
        report
    }

    fn add(&mut self, record: &Value) {
        match record["reason"].as_str() {
            Some(CargoCompiler::COMPILER_MESSAGE) => self.add_message(record),
            Some(CargoCompiler::COMPILER_ARTIFACT) => self.add_artifact(record),
            Some(CargoCompiler::BUILD_SCRIPT_EXECUTED) => self.add_build_script_run(record),
            _ => {}
        }
    }

    fn add_message(&mut self, record: &Value) {
        let message = &record["message"];
        if self.is_program(record) {
            return self.program_messages.push(message.to_string());
        }
        if message["level"].as_str() == Some(CargoCompiler::ERROR_LEVEL) {
            let rendered = message["rendered"].as_str().unwrap_or_default();
            let crate_name = record["target"]["name"].as_str().unwrap_or_default();
            self.dependency_errors
                .push(format!("crate `{crate_name}` failed to build:\n{rendered}"));
        }
    }

    fn add_artifact(&mut self, record: &Value) {
        if !self.is_program(record) {
            self.add_shared_crate(record);
        }
        if let Some(built) = self.built_file(record) {
            self.built = Some(built);
        }
    }

    fn add_shared_crate(&mut self, record: &Value) {
        let files = record["filenames"].as_array().into_iter().flatten();
        let shared: Vec<&Path> = files.filter_map(|file| self.shared_path(file)).collect();
        if shared.is_empty() {
            return;
        }
        let hashes: BTreeSet<String> = shared
            .into_iter()
            .filter_map(OutputName::unit_of)
            .map(str::to_string)
            .collect();
        if hashes.is_empty() {
            self.add_unhashed_crate(record);
        }
        if Self::is_path_crate(record) {
            self.path_packages.extend(Self::package_name(record));
        }
        self.hashed_units.extend(hashes);
    }

    fn add_unhashed_crate(&mut self, record: &Value) {
        let target = record["target"]["name"].as_str();
        if let Some((package, target)) = Self::package_name(record).zip(target) {
            let is_compiled = record["fresh"].as_bool() == Some(false);
            let unhashed_crate = UnhashedCrate::new(&package, target);
            *self.compile_counts.entry(unhashed_crate).or_default() += usize::from(is_compiled);
        }
    }

    fn is_path_crate(record: &Value) -> bool {
        record["package_id"]
            .as_str()
            .is_some_and(|id| id.starts_with(Self::PATH_PACKAGE_PREFIX))
    }

    fn shared_path<'p>(&self, path: &'p Value) -> Option<&'p Path> {
        Path::new(path.as_str()?)
            .strip_prefix(self.shared_root?)
            .ok()
    }

    fn package_name(record: &Value) -> Option<String> {
        let (location, version) = record["package_id"].as_str()?.rsplit_once('#')?;
        let name = match version.split_once('@') {
            Some((name, _)) => name,
            None => location.rsplit('/').next()?,
        };
        Some(name.to_string())
    }

    fn add_build_script_run(&mut self, record: &Value) {
        let output = self.shared_path(&record["out_dir"]);
        self.hashed_units
            .extend(output.and_then(OutputName::unit_of).map(str::to_string));
    }

    fn reported_units(&self) -> ReportedUnits {
        ReportedUnits {
            hashed: self.hashed_units.clone(),
            compile_counts: self.compile_counts.clone(),
            path_packages: self.path_packages.clone(),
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

    fn failure(&self, emitted: &EmittedCrate, entry: Span, stderr: &[u8]) -> BuildError {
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
    use std::path::{Path, PathBuf};

    use super::{CargoCompiler, CargoReport};
    use crate::build::shared_target::{ReportedUnits, UnhashedCrate};
    use crate::build::{CargoManifest, CargoTargetKind};

    struct ReportFixture;

    impl ReportFixture {
        const ROOT: &str = "/cache-0123456789abcdef/target";
        const CRATE_IN_A_USER_DIRECTORY: &str = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["/user-build/debug/deps/libanswer-cccccccccccccccc.rlib"],"executable":null}"#;
        const HASHED_CRATE: &str = r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#fake-json@1.0.0","target":{"name":"fake_json"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libfake_json-aaaaaaaaaaaaaaaa.rlib","/cache-0123456789abcdef/target/debug/deps/libfake_json-aaaaaaaaaaaaaaaa.rmeta"],"executable":null}"#;
        const UNHASHED_CRATE: &str = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libanswer.so","/cache-0123456789abcdef/target/debug/deps/libanswer.rlib"],"executable":null,"fresh":false}"#;
        const UNHASHED_RENAMED_CRATE: &str = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/folder#fake-shapes@0.1.0","target":{"name":"shapes"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libshapes.so"],"executable":null,"fresh":true}"#;
        const BUILD_SCRIPT_RUN: &str = r#"{"reason":"build-script-executed","package_id":"path+file:///work/answer#0.1.0","out_dir":"/cache-0123456789abcdef/target/debug/build/answer-bbbbbbbbbbbbbbbb/out"}"#;
        const PROGRAM: &str = r#"{"reason":"compiler-artifact","package_id":"path+file:///work/app#knave-program@0.1.0","target":{"name":"app-11111111"},"filenames":["/cache-0123456789abcdef/target/debug/app-11111111"],"executable":"/cache-0123456789abcdef/target/debug/app-11111111"}"#;

        fn report_of<R>(lines: &[&str], read: impl FnOnce(&CargoReport<'_>) -> R) -> R {
            let manifest =
                CargoManifest::new(CargoTargetKind::Bin, "app-11111111".to_string(), &[], &[]);
            let root = Some(Path::new(Self::ROOT));
            read(&CargoReport::read(&lines.join("\n"), &manifest, root))
        }

        fn units(lines: &[&str]) -> ReportedUnits {
            Self::report_of(lines, |report| report.reported_units())
        }

        fn hashed_units(lines: &[&str]) -> Vec<String> {
            Self::units(lines).hashed.into_iter().collect()
        }
    }

    #[test]
    fn a_report_names_a_crate_and_a_build_script_run_by_their_hashes() {
        assert_eq!(
            ReportFixture::hashed_units(&[
                ReportFixture::HASHED_CRATE,
                ReportFixture::BUILD_SCRIPT_RUN
            ]),
            ["aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb"]
        );
    }

    #[test]
    fn a_report_counts_how_often_the_run_compiled_a_crate_whose_files_have_no_hash() {
        let reported = ReportFixture::units(&[
            ReportFixture::UNHASHED_CRATE,
            ReportFixture::UNHASHED_RENAMED_CRATE,
        ]);
        assert!(reported.hashed.is_empty());
        assert_eq!(
            reported.compile_counts.into_iter().collect::<Vec<_>>(),
            [
                (UnhashedCrate::new("answer", "answer"), 1),
                (UnhashedCrate::new("fake-shapes", "shapes"), 0)
            ]
        );
    }

    #[test]
    fn a_report_names_the_packages_of_path_crates() {
        let reported =
            ReportFixture::units(&[ReportFixture::HASHED_CRATE, ReportFixture::UNHASHED_CRATE]);
        assert_eq!(
            reported.path_packages.into_iter().collect::<Vec<_>>(),
            ["answer"]
        );
    }

    #[test]
    fn a_report_leaves_out_a_crate_that_cargo_built_outside_the_shared_target() {
        let reported = ReportFixture::units(&[ReportFixture::CRATE_IN_A_USER_DIRECTORY]);
        assert!(reported.hashed.is_empty());
        assert!(reported.compile_counts.is_empty());
        assert!(reported.path_packages.is_empty());
    }

    #[test]
    fn a_report_with_the_program_names_every_unit_but_the_program() {
        let lines = [ReportFixture::HASHED_CRATE, ReportFixture::PROGRAM];
        assert_eq!(
            ReportFixture::report_of(&lines, |report| report.built.clone()),
            Some(Path::new(ReportFixture::ROOT).join("debug/app-11111111"))
        );
        assert_eq!(ReportFixture::hashed_units(&lines), ["aaaaaaaaaaaaaaaa"]);
    }

    #[test]
    fn the_shared_target_sits_in_the_user_cache_unless_cargo_target_dir_is_set() {
        let cache = Some(PathBuf::from("/cache/knave"));
        assert_eq!(
            CargoCompiler::target_for(false, cache.clone()),
            Some(PathBuf::from("/cache/knave/target"))
        );
        assert_eq!(CargoCompiler::target_for(true, cache), None);
    }

    #[test]
    fn without_a_cache_directory_cargo_keeps_its_own_target() {
        assert_eq!(CargoCompiler::target_for(false, None), None);
    }
}
