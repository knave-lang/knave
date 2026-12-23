use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_names::BoundNames;
use super::definition_key::DefinitionKey;
use super::export_use::ExportUse;
use super::file_role::FileRole;
use super::note_forms::NoteForms;
use super::project_files::ProjectFiles;
use super::public_exports::PublicExports;
use super::reference_graph::ReferenceGraph;
use super::rule_failure::RuleFailure;
use super::rule_host::{ProgramFacts, RuleHost};
use super::rule_program::RuleProgram;
use super::spanned_forms::SpannedForms;
use super::test_only_exports::TestOnlyExports;
use crate::core::{BindingId, CoreModule, References};
use crate::diagnostic::Diagnostic;
use crate::expand::Program;
use crate::interpret::{ListNesting, StepBudget};
use crate::reader::{Form, Symbol};
use crate::source::{SourceId, SourceMap, Span};

pub struct ProjectReads<'f, 'r> {
    files: &'f ProjectFiles,
    rules: &'r RuleProgram,
    sources: &'r SourceMap,
    graph: ReferenceGraph<DefinitionKey, SourceId>,
    tests: FxHashSet<DefinitionKey>,
    used_unseen: FxHashSet<DefinitionKey>,
    exported: FxHashSet<DefinitionKey>,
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
            graph: ReferenceGraph::default(),
            tests: FxHashSet::default(),
            used_unseen: FxHashSet::default(),
            exported: FxHashSet::default(),
        }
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
        let other_code = self.reached_by_other_code();
        let uses = self
            .exported
            .iter()
            .filter(|export| self.only_tests_read(export, &other_code))
            .map(|export| {
                let used = if other_code.contains(export) {
                    ExportUse::ItsModuleAndTests
                } else {
                    ExportUse::TestsAlone
                };
                (export.clone(), used)
            })
            .collect();
        TestOnlyExports::new(self.files, uses)
    }

    fn reached_by_other_code(&self) -> FxHashSet<DefinitionKey> {
        let reached_by_tests = self.graph.reached_from(self.tests.iter().cloned());
        let outside_tests = self
            .graph
            .definitions()
            .filter(|definition| !reached_by_tests.contains(*definition));
        let roots = outside_tests.chain(&self.used_unseen).cloned();
        self.graph.reached_around(&self.tests, roots)
    }

    fn only_tests_read(
        &self,
        export: &DefinitionKey,
        other_code: &FxHashSet<DefinitionKey>,
    ) -> bool {
        let mut readers = self.graph.outside_readers(export).peekable();
        !self.used_unseen.contains(export)
            && readers.peek().is_some()
            && readers.all(|reader| !other_code.contains(reader))
    }

    fn add_module(
        &mut self,
        read: &ReadModule<'_>,
        host: &mut RuleHost<'_>,
    ) -> Result<(), Diagnostic> {
        self.add_definitions(read);
        self.add_test_code(read);
        if self.files.role(read.span.source()) == FileRole::Test {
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
                self.graph.add(key, home, reads);
            }
        }
    }

    fn add_test_code(&mut self, read: &ReadModule<'_>) {
        for binding in read.definitions() {
            if self.is_in_test_file(read.program, binding) {
                let key = self.key(read.program, binding);
                self.tests.extend(key);
            }
        }
    }

    fn is_in_test_file(&self, program: &Program, binding: BindingId) -> bool {
        let span = program.bindings.get(binding).span();
        span.is_some_and(|span| self.files.role(span.source()) == FileRole::Test)
    }

    fn add_main(&mut self, read: &ReadModule<'_>) {
        let main = read
            .main()
            .filter(|main| !self.is_in_test_file(read.program, *main));
        let key = main.and_then(|main| self.key(read.program, main));
        self.used_unseen.extend(key);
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
                self.tests.extend(key);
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
                let binder = SpannedForms::symbol(name, read.span);
                if host.is_kept(binder, StepBudget::DEFAULT_LIMIT)? {
                    self.used_unseen.insert(key);
                } else {
                    self.exported.insert(key);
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
        self.used_unseen.extend(unseen);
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
