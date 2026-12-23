use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_names::BoundNames;
use super::definition_key::DefinitionKey;
use super::export_readers::ExportReaders;
use super::file_role::FileRole;
use super::note_forms::NoteForms;
use super::project_files::ProjectFiles;
use super::public_exports::PublicExports;
use super::rule_failure::RuleFailure;
use super::rule_host::{ProgramFacts, RuleHost};
use super::rule_program::RuleProgram;
use super::test_only_exports::TestOnlyExports;
use crate::core::{BindingId, CoreModule, References};
use crate::diagnostic::Diagnostic;
use crate::expand::Program;
use crate::interpret::{ListNesting, StepBudget};
use crate::reader::{Form, Symbol};
use crate::source::{SourceMap, Span};

pub struct ProjectReads<'f, 'r> {
    files: &'f ProjectFiles,
    rules: &'r RuleProgram,
    sources: &'r SourceMap,
    readers: ExportReaders,
    step_limit: u64,
}

struct ReadModule<'p> {
    program: &'p Program,
    module: &'p CoreModule,
    span: Span,
}

impl<'f, 'r> ProjectReads<'f, 'r> {
    pub fn new(files: &'f ProjectFiles, rules: &'r RuleProgram, sources: &'r SourceMap) -> Self {
        Self {
            files,
            rules,
            sources,
            readers: ExportReaders::default(),
            step_limit: StepBudget::DEFAULT_LIMIT,
        }
    }

    #[cfg(test)]
    pub fn with_step_limit(self, step_limit: u64) -> Self {
        Self { step_limit, ..self }
    }

    pub fn add(&mut self, program: &Program) -> Result<(), RuleFailure> {
        let names = BoundNames::new(FxHashMap::default());
        let mut host = RuleHost::new(
            self.rules,
            ProgramFacts {
                names: &names,
                bindings: &program.bindings,
                origins: program.call_origins.as_ref(),
                sources: self.sources,
            },
        );
        for module in program.project_modules() {
            if let Some(span) = module.first_form() {
                let read = ReadModule {
                    program,
                    module,
                    span,
                };
                self.add_module(&read, &mut host)
                    .map_err(|failure| self.rules.failure(failure))?;
            }
        }
        self.add_unseen_uses(program);
        Ok(())
    }

    pub fn into_test_only(self) -> TestOnlyExports<'f> {
        self.readers.into_test_only(self.files)
    }

    fn add_module(
        &mut self,
        read: &ReadModule<'_>,
        host: &mut RuleHost<'_>,
    ) -> Result<(), Diagnostic> {
        self.add_definitions(read);
        if self.files.role(read.span.source()) == FileRole::Test {
            self.add_test_file(read);
            return Ok(());
        }
        self.add_main(read);
        self.add_misplaced_tests(read, host)?;
        self.add_exports(read, host)
    }

    fn add_definitions(&mut self, read: &ReadModule<'_>) {
        let home = self.files.first_loaded(read.span.source());
        for (binding, value) in read.module.definitions() {
            if let Some(key) = self.key(read.program, binding) {
                let globals = References::of(value, &read.program.bindings).into_globals();
                let reads = globals
                    .into_iter()
                    .filter_map(|global| self.key(read.program, global))
                    .collect();
                self.readers.add_definition(key, home, reads);
            }
        }
    }

    fn add_test_file(&mut self, read: &ReadModule<'_>) {
        for binding in read.definitions() {
            let key = self.key(read.program, binding);
            self.readers.add_tests(key);
        }
    }

    fn add_main(&mut self, read: &ReadModule<'_>) {
        let key = read.main().and_then(|main| self.key(read.program, main));
        self.readers.add_used_unseen(key);
    }

    fn add_misplaced_tests(
        &mut self,
        read: &ReadModule<'_>,
        host: &mut RuleHost<'_>,
    ) -> Result<(), Diagnostic> {
        let notes = NoteForms::of(read.module, read.span);
        if notes.is_empty() {
            return Ok(());
        }
        let notes = ListNesting::form_list(notes, read.span).map_err(|deep| deep.at(read.span))?;
        let functions = host.test_functions(notes, read.span)?;
        let tests: FxHashSet<&str> = functions
            .iter()
            .filter_map(Form::as_symbol)
            .map(Symbol::name)
            .collect();
        for binding in read.introduced_definitions() {
            let name = read.program.bindings.get(binding).name();
            if tests.contains(name) {
                let key = self.key(read.program, binding);
                self.readers.add_tests(key);
            }
        }
        Ok(())
    }

    fn add_exports(
        &mut self,
        read: &ReadModule<'_>,
        host: &mut RuleHost<'_>,
    ) -> Result<(), Diagnostic> {
        for binding in read.exports() {
            if let Some(key) = self.key(read.program, binding) {
                let name = read.program.bindings.get(binding).name();
                if host.is_kept(name, read.span, self.step_limit)? {
                    self.readers.add_used_unseen([key]);
                } else {
                    self.readers.add_export(key);
                }
            }
        }
        Ok(())
    }

    fn add_unseen_uses(&mut self, program: &Program) {
        let ran = program
            .project_modules()
            .flat_map(CoreModule::definitions)
            .map(|(binding, _)| binding)
            .filter(|binding| program.compile_time_roots.contains(*binding));
        let unseen: Vec<DefinitionKey> = PublicExports::of(program, self.files)
            .chain(ran)
            .filter_map(|binding| self.key(program, binding))
            .collect();
        self.readers.add_used_unseen(unseen);
    }

    fn key(&self, program: &Program, binding: BindingId) -> Option<DefinitionKey> {
        DefinitionKey::of(binding, &program.bindings, self.files)
    }
}

impl ReadModule<'_> {
    fn main(&self) -> Option<BindingId> {
        let bindings = &self.program.bindings;
        self.definitions()
            .find(|binding| bindings.get(*binding).name() == Program::WRITTEN_ENTRY_FUNCTION)
    }

    fn introduced_definitions(&self) -> impl Iterator<Item = BindingId> {
        let bindings = &self.program.bindings;
        self.definitions()
            .filter(|binding| bindings.origin(*binding).is_introduced())
    }

    fn exports(&self) -> impl Iterator<Item = BindingId> {
        self.definitions()
            .filter(|binding| self.module.exports().contains(*binding))
    }

    fn definitions(&self) -> impl Iterator<Item = BindingId> {
        self.module.definitions().map(|(binding, _)| binding)
    }
}

#[cfg(test)]
mod tests {
    use super::ProjectReads;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::project_files::ProjectFiles;
    use crate::lint::rule_program::RuleProgram;

    #[test]
    fn a_kept_test_past_its_step_limit_does_not_fail_the_reads() {
        const ONE_STEP: u64 = 1;
        let source = ExpandedSource::expand("(export area)\n(defn area (width) width)");
        let rules = RuleProgram::expand_from_sources().expect("the lint rules expand");
        let files = ProjectFiles::default();
        let mut reads =
            ProjectReads::new(&files, &rules, source.sources()).with_step_limit(ONE_STEP);
        assert!(reads.add(source.program()).is_ok());
    }
}
