use std::ops::Range;
use std::path::{Path, PathBuf};

use super::crate_name::CrateName;
use super::evaluation_output::EvaluationOutput;
use super::evaluation_request::EvaluationRequest;
use super::exit_status::ExitStatus;
use super::library_walk::FetchingStore;
use super::located_program::LocatedProgram;
use super::located_project::LocatedProject;
use super::module_of_sources::ModuleOfSources;
use super::program_file::ProgramFile;
use super::rustc_route::RustcRoute;
use super::standard_error::StandardError;
use super::temporary_directory::TemporaryDirectory;
use super::terminal::{SourceLoader, Terminal};
use crate::build::BuildProfile;
use crate::check::ProgramChecker;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::emit::EmittedCrate;
use crate::expand::{ExpandProblems, ExpansionSession, GeneratedEntry, Program, ResultPrinter};
use crate::modules::ModuleSources;
use crate::ownership::EnforcedOwnership;
use crate::reader::Form;
use crate::source::{SourceId, Span, TextPosition};
use crate::types::{FormResult, TypedProgram};

pub struct EvalCommand {
    module: ModuleText,
    root: Option<PathBuf>,
    forms: FormsText,
    profile: BuildProfile,
    output: Box<dyn EvaluationOutput>,
}

pub struct EvaluationSettings {
    pub profile: BuildProfile,
    pub output: Box<dyn EvaluationOutput>,
}

pub enum ModuleText {
    File(PathBuf),
    StandardInput(PathBuf),
    Loaded(Box<ModuleOfSources>),
}

pub struct FormsText {
    name: String,
    text: String,
    position: Option<TextPosition>,
}

impl EvalCommand {
    const COMMAND: &str = "eval";

    pub fn new(
        module: ModuleText,
        root: Option<PathBuf>,
        forms: FormsText,
        settings: EvaluationSettings,
    ) -> Self {
        Self {
            module,
            root,
            forms,
            profile: settings.profile,
            output: settings.output,
        }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        self.output.attach(terminal);
        let status = match self.evaluate(terminal) {
            Ok(status) | Err(status) => status,
        };
        self.output.finish(status);
        status
    }

    fn evaluate(&self, terminal: &mut Terminal) -> Result<ExitStatus, ExitStatus> {
        let module = self.load_module(terminal)?;
        let anchor = module.anchor();
        let ranges = self.forms.ranges(terminal, self.module.path(), anchor)?;
        let expanded = self.expand(terminal, module, &ranges)?;
        let module_warnings = self.module.check(terminal, &expanded.program)?.warnings;
        terminal
            .source_report()
            .print(&expanded.definition_notes())
            .passed()?;
        let Some(entry) = expanded.entry(terminal)? else {
            return Ok(ExitStatus::Success);
        };
        let enclosing = self.forms.enclosing(anchor);
        let shown = ShownWarnings::new(expanded.forms_source, enclosing, module_warnings);
        let checked = expanded.checked_with_printing(terminal, &entry, &shown)?;
        self.emit_and_run(terminal, checked)
    }

    fn emit_and_run(
        &self,
        terminal: &mut Terminal,
        checked: CheckedEvaluation,
    ) -> Result<ExitStatus, ExitStatus> {
        let emitted = terminal.emission()?.emit(&checked.program)?;
        self.build_and_run(terminal, &emitted, checked.printed_forms)
    }

    fn expand(
        &self,
        terminal: &mut Terminal,
        module: ModuleOfSources,
        ranges: &[Range<usize>],
    ) -> Result<ExpandedEvaluation, ExitStatus> {
        let request = EvaluationRequest {
            evaluated: self.forms.module_spans(module.anchor(), ranges),
            module,
        };
        terminal
            .expansion()
            .sessions()
            .within_evaluation(&request, |session| {
                ExpandedEvaluation::new(session, &request, &self.forms, self.output.as_ref())
            })
    }

    fn load_module(&self, terminal: &mut Terminal) -> Result<ModuleOfSources, ExitStatus> {
        Ok(ModuleOfSources {
            file: self.module_file(terminal)?,
            sources: self.module.load(terminal)?,
        })
    }

    fn module_file(&self, terminal: &mut Terminal) -> Result<ProgramFile, ExitStatus> {
        if let Some(file) = self.module.loaded_file() {
            return Ok(file);
        }
        let path = self.module.path().to_path_buf();
        match &self.root {
            Some(root) => Self::file_within(path, root, terminal),
            None => {
                let program = LocatedProgram::of_file(path, terminal)?;
                Self::refuse_crates(program.project(), terminal)?;
                Ok(program.file().clone())
            }
        }
    }

    fn file_within(
        path: PathBuf,
        root: &Path,
        terminal: &mut Terminal,
    ) -> Result<ProgramFile, ExitStatus> {
        let project = LocatedProject::enter_from(
            &ProgramFile::directory_of(&path),
            terminal,
            FetchingStore::default(),
        )?;
        Self::refuse_crates(project.as_ref(), terminal)?;
        let file = ProgramFile::within(path, root.to_path_buf());
        Ok(LocatedProject::lend_libraries(project.as_ref(), file))
    }

    fn refuse_crates(
        project: Option<&LocatedProject>,
        terminal: &Terminal,
    ) -> Result<(), ExitStatus> {
        match project {
            Some(project) => project.refuse_crates(Self::COMMAND, terminal),
            None => Ok(()),
        }
    }

    fn build_and_run(
        &self,
        terminal: &mut Terminal,
        emitted: &EmittedCrate,
        printed_forms: Vec<usize>,
    ) -> Result<ExitStatus, ExitStatus> {
        let directory = TemporaryDirectory::create().map_err(Self::report_no_build_directory)?;
        let crate_name = CrateName::of(self.module.path());
        let binary = crate_name.path_in(directory.path());
        let route = RustcRoute::new(directory.path().to_path_buf(), &crate_name, &binary);
        terminal
            .crate_build()
            .compile(emitted, &route, self.profile)?;
        Ok(self.output.run(&binary, printed_forms).status())
    }

    fn report_no_build_directory(error: std::io::Error) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: cannot create a build directory: {error}"
        ));
        ExitStatus::Environment
    }
}

impl ModuleText {
    fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::StandardInput(path) => path,
            Self::Loaded(module) => module.file.path(),
        }
    }

    fn loaded_file(&self) -> Option<ProgramFile> {
        match self {
            Self::Loaded(module) => Some(module.file.clone()),
            Self::File(_) | Self::StandardInput(_) => None,
        }
    }

    fn load(&self, terminal: &mut Terminal) -> Result<Vec<SourceId>, ExitStatus> {
        match self {
            Self::File(path) => Ok(vec![terminal.sources().load(path)?]),
            Self::StandardInput(path) => match ModuleSources::read_standard_input() {
                Ok(text) => Ok(vec![terminal.sources().add(path.display(), text)]),
                Err(error) => Err(ExitStatus::report_unreadable_input(&error)),
            },
            Self::Loaded(module) => Ok(module.sources.clone()),
        }
    }

    fn check(
        &self,
        terminal: &mut Terminal,
        program: &Program,
    ) -> Result<TypedProgram, ExitStatus> {
        match self {
            Self::Loaded(..) => terminal.checking().check_silently(program),
            Self::File(_) | Self::StandardInput(_) => terminal.checking().check(program),
        }
    }
}

impl FormsText {
    const SOURCE_NAME: &'static str = "<eval>";

    pub fn new(text: String, position: Option<TextPosition>) -> Self {
        Self::named(Self::SOURCE_NAME.to_string(), text, position)
    }

    pub fn named(name: String, text: String, position: Option<TextPosition>) -> Self {
        Self {
            name,
            text,
            position,
        }
    }

    fn ranges(
        &self,
        terminal: &Terminal,
        module: &Path,
        module_source: SourceId,
    ) -> Result<Vec<Range<usize>>, ExitStatus> {
        let mut scratch = terminal.scratch();
        let module_text = terminal.source_file(module_source).text().to_string();
        let mut sources = scratch.sources();
        let enclosing = sources.add(module.display(), module_text);
        let source = self.add_to(&mut sources, enclosing, module)?;
        let forms = sources.read(source)?;
        Ok(forms.iter().map(|form| form.span().range()).collect())
    }

    fn add_to(
        &self,
        sources: &mut SourceLoader<'_>,
        enclosing: SourceId,
        module: &Path,
    ) -> Result<SourceId, ExitStatus> {
        let Some(position) = self.position else {
            return Ok(sources.add(&self.name, &self.text));
        };
        sources
            .add_inside(enclosing, position, &self.text)
            .ok_or_else(|| Self::report_misplaced(module, position))
    }

    fn add_to_session(&self, session: &mut ExpansionSession<'_>, module: SourceId) -> SourceId {
        match self.position {
            Some(position) => session
                .add_source_inside(module, position, &self.text)
                .expect("the forms were found at their position before expansion"),
            None => session.add_source(&self.name, &self.text),
        }
    }

    fn enclosing(&self, module: SourceId) -> Option<SourceId> {
        self.position.map(|_| module)
    }

    fn module_spans(&self, module: SourceId, ranges: &[Range<usize>]) -> Vec<Span> {
        if self.position.is_none() {
            return Vec::new();
        }
        ranges
            .iter()
            .map(|range| Span::new(module, range.clone()))
            .collect()
    }

    fn report_misplaced(module: &Path, position: TextPosition) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: the forms are not the text of `{}` at {position}",
            module.display()
        ));
        ExitStatus::UsageError
    }
}

struct ExpandedEvaluation {
    program: Program,
    forms_source: SourceId,
    entry: Option<Result<GeneratedEntry, Diagnostics>>,
    definitions: Vec<Span>,
    printer: ResultPrinter,
    form_numbers: Vec<usize>,
}

struct CheckedEvaluation {
    program: TypedProgram,
    printed_forms: Vec<usize>,
}

impl ExpandedEvaluation {
    fn new(
        mut session: ExpansionSession<'_>,
        request: &EvaluationRequest,
        text: &FormsText,
        output: &dyn EvaluationOutput,
    ) -> Result<Self, Diagnostics> {
        let forms_source = text.add_to_session(&mut session, request.module.anchor());
        let forms = session.read(forms_source)?;
        let definitions = Self::definitions(&session, request);
        let (form_numbers, running): (Vec<usize>, Vec<Form>) = (1..)
            .zip(forms)
            .filter(|(_, form)| !Self::is_definition(&definitions, form))
            .unzip();
        let entry = Self::generated_entry(&mut session, &running);
        let printer = output.printer(&mut session)?;
        Ok(Self {
            program: session.finish()?,
            forms_source,
            entry,
            definitions,
            printer,
            form_numbers,
        })
    }

    fn definitions(session: &ExpansionSession<'_>, request: &EvaluationRequest) -> Vec<Span> {
        request
            .evaluated
            .iter()
            .copied()
            .filter(|span| session.defines(*span))
            .collect()
    }

    fn is_definition(definitions: &[Span], form: &Form) -> bool {
        definitions
            .iter()
            .any(|definition| definition.range() == form.span().range())
    }

    fn generated_entry(
        session: &mut ExpansionSession<'_>,
        running: &[Form],
    ) -> Option<Result<GeneratedEntry, Diagnostics>> {
        let span = Self::span_of(running)?;
        Some(session.generated_entry(running, span))
    }

    fn span_of(forms: &[Form]) -> Option<Span> {
        let first = forms.first()?.span();
        let last = forms.last()?.span();
        Some(Span::new(
            first.source(),
            first.range().start..last.range().end,
        ))
    }

    fn definition_notes(&self) -> Diagnostics {
        let mut notes = Diagnostics::default();
        for span in &self.definitions {
            notes.push(ExpandProblems::evaluated_definition(*span));
        }
        notes
    }

    fn entry(&self, terminal: &Terminal) -> Result<Option<GeneratedEntry>, ExitStatus> {
        self.entry
            .clone()
            .transpose()
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))
    }

    fn checked_with_printing(
        self,
        terminal: &mut Terminal,
        entry: &GeneratedEntry,
        shown: &ShownWarnings,
    ) -> Result<CheckedEvaluation, ExitStatus> {
        let mut program = self.program;
        program.enter(entry);
        program.check_also(self.printer.bound_holder());
        let results = ProgramChecker::form_results(&program, self.printer.bound_holder())
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))?;
        terminal
            .source_report()
            .print(&Self::result_notes(&results))
            .passed()?;
        let printed = Self::printed(&results);
        program.enter(&entry.printing(&self.printer, &printed));
        let printed_forms = printed
            .iter()
            .map(|position| self.form_numbers[*position])
            .collect();
        Ok(CheckedEvaluation {
            program: terminal
                .checking()
                .check_showing::<EnforcedOwnership>(&program, |warning| shown.shows(warning))?,
            printed_forms,
        })
    }

    fn result_notes(results: &[FormResult]) -> Diagnostics {
        let mut notes = Diagnostics::default();
        for result in results {
            if let FormResult::Unprintable(note) = result {
                notes.push(note.clone());
            }
        }
        notes
    }

    fn printed(results: &[FormResult]) -> Vec<usize> {
        results
            .iter()
            .enumerate()
            .filter(|(_, result)| matches!(result, FormResult::Printable))
            .map(|(position, _)| position)
            .collect()
    }
}

struct ShownWarnings {
    forms_source: SourceId,
    enclosing: Option<SourceId>,
    module_warnings: Vec<(Option<DiagnosticCode>, Span)>,
}

impl ShownWarnings {
    fn new(
        forms_source: SourceId,
        enclosing: Option<SourceId>,
        module_warnings: Diagnostics,
    ) -> Self {
        Self {
            forms_source,
            enclosing,
            module_warnings: module_warnings
                .in_source_order()
                .into_iter()
                .map(|warning| (warning.code().cloned(), warning.primary().span()))
                .collect(),
        }
    }

    fn shows(&self, warning: &Diagnostic) -> bool {
        warning.primary().span().source() == self.forms_source && !self.module_reported(warning)
    }

    fn module_reported(&self, warning: &Diagnostic) -> bool {
        let Some(enclosing) = self.enclosing else {
            return false;
        };
        let place = Span::new(enclosing, warning.primary().span().range());
        self.module_warnings
            .contains(&(warning.code().cloned(), place))
    }
}
