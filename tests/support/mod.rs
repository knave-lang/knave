mod agreement;
mod child_input;
mod example_folder;
mod example_layout;
mod explanation_examples;
mod fixture_glob;
mod fixture_queue;
mod formatting;
mod guide_links;
mod headers;
mod heavy_run_probe;
mod held_panic;
mod lint_fixture;
mod project_example;
mod read_back_agreement;
mod reference_index;
mod reference_page;
mod reports;
mod saved_prelude;
mod shared_outcomes;
mod skill_page;
mod stage_outcome;
mod stage_run;
mod stage_test_source;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use knave::build::{BuildError, BuildProfile, EmittedFormatting, RustCompiler};
use knave::check::ProgramChecker;
use knave::cli::EmbeddedPrelude;
use knave::core::{BindingArena, CorePrinter, ExprKind, Item, ItemKind, Leaf, Literal, ModulePath};
use knave::diagnostic::{DiagnosticRenderer, Diagnostics};
use knave::emit::{EmittedCrate, RustEmitter};
use knave::expand::{Expander, PreludeState, Program};
use knave::format::{FormatFailure, FormattedSource};
use knave::language::Language;
use knave::modules::ModuleSources;
use knave::ownership::{
    EnforcedOwnership, LoanFacts, OwnershipGate, TextDecisions, TextReportOwnership,
    WaivedOwnership,
};
use knave::project::{Project, ProjectReader};
use knave::reader::Reader;
use knave::source::{SourceId, SourceMap, Span};
use knave::types::TypedProgram;
use rustc_hash::FxHashMap;

use child_input::ChildInput;

pub use agreement::AgreementReport;
pub use explanation_examples::{ExampleDiagnostic, ExplanationExamples};
pub use fixture_glob::FixtureGlob;
pub use fixture_queue::FixtureQueue;
pub use formatting::{FormatFailures, ShapeLookup};
pub use guide_links::GuideLinks;
pub use headers::HeaderAgreement;
pub use heavy_run_probe::HeavyRunProbe;
pub use lint_fixture::LintFixture;
pub use read_back_agreement::ReadBackAgreement;
pub use reference_index::ReferenceIndex;
pub use reference_page::{PreludePages, ReferencePage};
pub use reports::FixtureReports;
pub use saved_prelude::SavedPreludeAgreement;
pub use shared_outcomes::SharedOutcomes;
pub use skill_page::SkillPage;
pub use stage_outcome::StageOutcome;
pub use stage_run::StageRun;
pub use stage_test_source::StageTestSource;

pub struct Fixture {
    sources: SourceMap,
    entry: SourceId,
    path: PathBuf,
    prelude: Option<PreludeState>,
}

impl Fixture {
    pub const FIXTURE_ROOT: &str = "tests/fixtures";
    const RUN_DEADLINE: Duration = Duration::from_secs(10);
    const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(10);
    const PANIC_THREAD: &str = "thread '";
    const PANIC_LOCATION: &str = " panicked at ";
    const PATH_SEPARATOR: char = '/';

    pub fn path_of(name: &str) -> PathBuf {
        Self::root().join(name)
    }

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::FIXTURE_ROOT)
    }

    pub fn load(path: &Path) -> Self {
        let text = fs::read_to_string(path).expect("fixture is readable");
        Self::of_text(path, text)
    }

    pub fn of_text(path: &Path, text: String) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(Self::display_name(path), text);
        Self {
            sources,
            entry,
            path: path.to_path_buf(),
            prelude: None,
        }
    }

    pub fn with_saved_prelude(self, prelude: PreludeState) -> Self {
        Self {
            prelude: Some(prelude),
            ..self
        }
    }

    pub fn stage_outcome(self) -> StageOutcome {
        match self.stage_name().as_str() {
            "expand" => StageOutcome::Reported(self.expand_report()),
            "check" => StageOutcome::Reported(self.check_report()),
            _ => self.emit_outcome(),
        }
    }

    pub fn read_report(&self) -> String {
        match Reader::new(self.sources.file(self.entry)).read() {
            Ok(forms) => forms.iter().map(|form| format!("{form}\n")).collect(),
            Err(diagnostics) => self.render(&diagnostics),
        }
    }

    pub fn project_report(&self) -> String {
        match self.project() {
            Ok(project) => format!("{project:#?}\n"),
            Err(diagnostics) => self.render(&diagnostics),
        }
    }

    pub fn project(&self) -> Result<Project, Diagnostics> {
        let file = self.sources.file(self.entry);
        let whole_file = Span::new(self.entry, 0..file.text().len());
        let reader = ProjectReader::new(EmbeddedPrelude::project_vocabulary());
        Reader::new(file)
            .read()
            .and_then(|forms| reader.read(&forms, whole_file))
    }

    pub fn format_report(&self) -> String {
        let input = self.sources.file(self.entry);
        let lookup = ShapeLookup::beside(&self.path);
        match EmbeddedPrelude::source_formatter().format(input, &lookup) {
            Ok(formatted) => self.formatted_report(input.text(), formatted),
            Err(FormatFailure::Unreadable(diagnostics)) => self.render(&diagnostics),
            Err(failure) => panic!(
                "formatting {} fails its check: {failure:?}",
                self.path.display()
            ),
        }
    }

    fn formatted_report(&self, input: &str, formatted: FormattedSource) -> String {
        let mut warnings = formatted.missing_modules;
        warnings.extend(formatted.warnings);
        if warnings.is_empty() {
            return format!("{input}\n---\n{}", formatted.text);
        }
        format!(
            "{input}\n---\n{}\n---\n{}",
            formatted.text,
            self.render(&warnings)
        )
    }

    fn expand_report(mut self) -> String {
        match self.expand() {
            Ok(program) if program.warnings.is_empty() => Self::printed_core(&program),
            Ok(program) => format!(
                "{}\n\n{}",
                self.render(&program.warnings),
                Self::printed_core(&program)
            ),
            Err(diagnostics) => self.render(&diagnostics),
        }
    }

    fn printed_core(program: &Program) -> String {
        CorePrinter::new(&program.bindings).module(program.entry_module())
    }

    pub fn string_definitions(mut self) -> FxHashMap<String, String> {
        let program = self.expand().unwrap_or_else(|diagnostics| {
            panic!("the fixture expands:\n{}", self.render(&diagnostics))
        });
        program
            .entry_module()
            .items
            .iter()
            .filter_map(|item| Self::string_definition(&program.bindings, item))
            .collect()
    }

    fn string_definition(bindings: &BindingArena, item: &Item) -> Option<(String, String)> {
        let ItemKind::Def(binding, value) = &item.kind else {
            return None;
        };
        let ExprKind::Leaf(Leaf::Literal(Literal::String(text))) = value.kind() else {
            return None;
        };
        Some((bindings.get(*binding).name().to_string(), text.to_string()))
    }

    fn check_report(mut self) -> String {
        match self.checked() {
            Ok(program) if program.warnings.is_empty() => program.entry_signatures(),
            Ok(program) => format!(
                "{}\n\n{}",
                self.render(&program.warnings),
                program.entry_signatures()
            ),
            Err(diagnostics) => self.render(&diagnostics),
        }
    }

    pub fn loan_report(self) -> String {
        self.waived_report::<WaivedOwnership>(|program, sources| {
            LoanFacts::of(program).report(sources)
        })
    }

    pub fn text_report(self) -> String {
        self.waived_report::<TextReportOwnership>(|program, sources| {
            TextDecisions::of(program).report(sources)
        })
    }

    fn waived_report<Gate: OwnershipGate>(
        mut self,
        report: impl FnOnce(&TypedProgram, &SourceMap) -> String,
    ) -> String {
        let checked = self
            .expand()
            .and_then(|program| ProgramChecker::check::<Gate>(&program));
        match checked {
            Ok(program) => report(&program, &self.sources),
            Err(diagnostics) => self.render(&diagnostics),
        }
    }

    pub fn first_reported_code(self) -> Option<String> {
        self.reported_diagnostics()
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .find(|code| !code.is_empty())
    }

    pub fn reported_diagnostics(mut self) -> Vec<ExampleDiagnostic> {
        self.first_reporting_stage()
            .in_source_order()
            .into_iter()
            .map(|diagnostic| ExampleDiagnostic {
                code: diagnostic
                    .code()
                    .map_or_else(String::new, |code| code.as_str().to_string()),
                title: diagnostic.title().to_string(),
            })
            .collect()
    }

    fn first_reporting_stage(&mut self) -> Diagnostics {
        match self.checked() {
            Err(diagnostics) => diagnostics,
            Ok(program) if Self::reports_a_code(&program.warnings) => program.warnings,
            Ok(program) => self.emit_stage(program),
        }
    }

    fn emit_stage(&mut self, program: TypedProgram) -> Diagnostics {
        match self.emit_program(&program) {
            Err(diagnostics) => diagnostics,
            Ok(emitted) => self.compiled(&emitted).err().unwrap_or(program.warnings),
        }
    }

    fn reports_a_code(diagnostics: &Diagnostics) -> bool {
        diagnostics
            .in_source_order()
            .into_iter()
            .any(|diagnostic| diagnostic.code().is_some())
    }

    fn emit_outcome(mut self) -> StageOutcome {
        match self.emit() {
            Ok(emitted) => StageOutcome::Emitted(emitted),
            Err(diagnostics) => StageOutcome::Reported(self.render(&diagnostics)),
        }
    }

    pub fn run_report_of(self, outcome: &StageOutcome) -> String {
        match outcome {
            StageOutcome::Reported(report) => report.clone(),
            StageOutcome::Emitted(emitted) => match self.compiled(emitted) {
                Ok(binary) => self.report_of(&binary),
                Err(diagnostics) => self.refusal_report(&diagnostics),
            },
        }
    }

    fn refusal_report(mut self, diagnostics: &Diagnostics) -> String {
        let read_every_source = self.expand();
        assert!(read_every_source.is_ok(), "an emitted fixture expands");
        self.render(diagnostics)
    }

    pub fn run_report(mut self) -> String {
        match self.built_binary() {
            Ok(binary) => self.report_of(&binary),
            Err(report) => report,
        }
    }

    pub fn run_failure(mut self) -> Option<String> {
        match self.built_binary() {
            Ok(binary) => self.failure_of(&binary),
            Err(report) => Some(report),
        }
    }

    fn built_binary(&mut self) -> Result<PathBuf, String> {
        let emitted = self
            .emit()
            .map_err(|diagnostics| self.render(&diagnostics))?;
        self.compiled(&emitted)
            .map_err(|diagnostics| self.render(&diagnostics))
    }

    fn compiled(&self, emitted: &EmittedCrate) -> Result<PathBuf, Diagnostics> {
        let directory = self.build_directory();
        let binary = directory.join(self.module_name());
        match RustCompiler::new(directory, BuildProfile::Debug).compile(
            emitted,
            "fixture",
            &binary,
            self.entry_span(),
        ) {
            Ok(()) => Ok(binary),
            Err(BuildError::Program(diagnostics)) => Err(diagnostics),
            Err(BuildError::Environment(message)) => {
                panic!("the build environment failed: {message}")
            }
            Err(BuildError::Interrupted) => panic!("rustc was interrupted"),
        }
    }

    fn failure_of(&self, binary: &Path) -> Option<String> {
        let output = self.run(binary);
        let failed = !output.status.success();
        failed.then(|| String::from_utf8_lossy(&output.stderr).into_owned())
    }

    fn build_directory(&self) -> PathBuf {
        static NEXT_BUILD: AtomicUsize = AtomicUsize::new(0);
        let build = NEXT_BUILD.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "{}-run-{}-{}-{}-{build}",
            Language::NAME,
            std::process::id(),
            self.stage_name(),
            self.module_name()
        ))
    }

    fn stage_name(&self) -> String {
        let stage = self.directory();
        let name = stage
            .file_name()
            .expect("fixtures live in a stage directory");
        name.to_string_lossy().into_owned()
    }

    fn arguments(&self) -> Vec<String> {
        let arguments = self.path.with_extension("arguments");
        match fs::read_to_string(arguments) {
            Ok(text) => text.lines().map(str::to_string).collect(),
            Err(_) => Vec::new(),
        }
    }

    fn emit(&mut self) -> Result<EmittedCrate, Diagnostics> {
        let program = self.checked()?;
        self.emit_program(&program)
    }

    fn emit_program(&self, program: &TypedProgram) -> Result<EmittedCrate, Diagnostics> {
        let emitted = RustEmitter::emit(program, self.entry_span())?;
        Ok(EmittedFormatting::within(EmittedFormatting::TIME_LIMIT)
            .apply(&emitted)
            .expect("rustfmt formats the emitted Rust"))
    }

    fn checked(&mut self) -> Result<TypedProgram, Diagnostics> {
        let program = self.expand()?;
        ProgramChecker::check::<EnforcedOwnership>(&program)
    }

    fn entry_span(&self) -> Span {
        Span::new(self.entry, 0..0)
    }

    fn report_of(&self, binary: &Path) -> String {
        let output = self.run(binary);
        let stdout = String::from_utf8(output.stdout).expect("fixtures print text");
        let stderr = String::from_utf8(output.stderr).expect("fixtures print text");
        if stderr.is_empty() && output.status.success() {
            stdout
        } else {
            let code = output
                .status
                .code()
                .map_or_else(|| "a signal".to_string(), |code| code.to_string());
            let stderr = Self::without_run_details(&stderr);
            format!("{stdout}stderr:\n{stderr}exit code: {code}\n")
        }
    }

    fn without_run_details(stderr: &str) -> String {
        stderr
            .split_inclusive('\n')
            .map(|line| Self::panic_header(line).unwrap_or_else(|| line.to_string()))
            .collect()
    }

    fn panic_header(line: &str) -> Option<String> {
        let rest = line.strip_prefix(Self::PANIC_THREAD)?;
        let (thread, location) = rest.split_once(Self::PANIC_LOCATION)?;
        let name = thread.split(Self::PANIC_THREAD.chars().last()?).next()?;
        let file = location.rsplit(Self::PATH_SEPARATOR).next()?;
        Some(format!(
            "{}{name}'{}{file}",
            Self::PANIC_THREAD,
            Self::PANIC_LOCATION
        ))
    }

    fn run(&self, binary: &Path) -> Output {
        let mut child = Command::new(binary)
            .args(self.arguments())
            .current_dir(self.directory())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiled fixture runs");
        let offer = Self::offer(ChildInput::taken_from(&mut child), self.standard_input());
        let stdout = Self::collect(child.stdout.take().expect("the fixture's stdout is piped"));
        let stderr = Self::collect(child.stderr.take().expect("the fixture's stderr is piped"));
        let status = Self::await_exit(&mut child);
        offer.join().expect("the standard input offer ends");
        Output {
            status,
            stdout: stdout.join().expect("the fixture's stdout is collected"),
            stderr: stderr.join().expect("the fixture's stderr is collected"),
        }
    }

    fn collect(mut stream: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            stream
                .read_to_end(&mut bytes)
                .expect("the fixture's output is readable");
            bytes
        })
    }

    fn await_exit(child: &mut Child) -> ExitStatus {
        let deadline = Instant::now() + Self::RUN_DEADLINE;
        loop {
            if let Some(status) = child
                .try_wait()
                .expect("the compiled fixture's status is readable")
            {
                return status;
            }
            if Instant::now() >= deadline {
                Self::stop_past_deadline(child);
            }
            thread::sleep(Self::EXIT_POLL_INTERVAL);
        }
    }

    fn stop_past_deadline(child: &mut Child) -> ! {
        child.kill().expect("the compiled fixture stops");
        panic!("the compiled fixture ran past its deadline");
    }

    fn standard_input(&self) -> Vec<u8> {
        fs::read(self.path.with_extension("stdin")).unwrap_or_default()
    }

    fn offer(input: ChildInput, bytes: Vec<u8>) -> JoinHandle<()> {
        thread::spawn(move || input.offer(&bytes))
    }

    fn expand(&mut self) -> Result<knave::expand::Program, Diagnostics> {
        let module_sources = ModuleSources::new(self.directory(), self.display_directory());
        let module_path = ModulePath::new(self.module_name());
        let expander = match self.prelude.take() {
            Some(prelude) => Expander::with_prelude(&mut self.sources, module_sources, prelude),
            None => Expander::new(&mut self.sources, module_sources),
        };
        expander.expand(module_path, self.entry)
    }

    fn render(&self, diagnostics: &Diagnostics) -> String {
        DiagnosticRenderer::plain(&self.sources).render_all(diagnostics)
    }

    fn directory(&self) -> PathBuf {
        self.path
            .parent()
            .expect("fixtures live in a directory")
            .to_path_buf()
    }

    fn display_directory(&self) -> PathBuf {
        PathBuf::from(Self::display_name(&self.directory()))
    }

    fn module_name(&self) -> String {
        let stem = self.path.file_stem().expect("fixtures have a file name");
        stem.to_string_lossy().into_owned()
    }

    pub fn display_name(path: &Path) -> String {
        path.strip_prefix(Self::root())
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

#[cfg(test)]
mod run_details_tests {
    use super::Fixture;

    #[test]
    fn stripping_run_details_keeps_every_line_ending() {
        let stderr = "first\r\nthread 'main' (42) panicked at /tmp/run/main.rs:3:9:\nlast";
        assert_eq!(
            Fixture::without_run_details(stderr),
            "first\r\nthread 'main' panicked at main.rs:3:9:\nlast"
        );
    }
}
