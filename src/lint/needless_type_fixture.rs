use std::cell::Cell;
use std::path::{Path, PathBuf};

use super::declared_functions::DeclaredFunctions;
use super::linted_program::LintedProgram;
use super::needless_type_lint::NeedlessTypeLint;
use super::program_position::ProgramPosition;
use super::program_run::ProgramRun;
use crate::check::ProgramChecker;
use crate::core::{CoreModule, ModulePath};
use crate::diagnostic::Diagnostics;
use crate::expand::{Expander, Program};
use crate::modules::ModuleSources;
use crate::ownership::EnforcedOwnership;
use crate::project::LintLevel;
use crate::source::{SourceId, SourceMap};
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub enum Emission {
    Unchanged,
    DifferentEachTime,
}

pub struct ScriptedRun {
    emission: Emission,
    failing_check: Option<usize>,
    needs: Vec<DeclarationNeed>,
    checks: usize,
    emissions: Cell<usize>,
}

pub struct DeclarationNeed {
    declarations: &'static [&'static str],
    marker_function: &'static str,
}

impl DeclarationNeed {
    pub fn of(declarations: &'static [&'static str], marker_function: &'static str) -> Self {
        Self {
            declarations,
            marker_function,
        }
    }

    fn is_broken_in(&self, program: &Program) -> bool {
        self.program_defines_its_marker_function(program) && self.declarations_are_removed(program)
    }

    fn program_defines_its_marker_function(&self, program: &Program) -> bool {
        program
            .project_modules()
            .flat_map(CoreModule::definitions)
            .any(|(binding, _)| program.bindings.get(binding).name() == self.marker_function)
    }

    fn declarations_are_removed(&self, program: &Program) -> bool {
        let names: Vec<String> = self
            .declarations
            .iter()
            .map(|name| name.to_string())
            .collect();
        let module = ModulePath::new(NeedlessTypeFixture::MODULE);
        DeclaredFunctions::new(program)
            .named_in(&module, &names)
            .is_empty()
    }
}

impl ScriptedRun {
    pub fn emitting(emission: Emission) -> Self {
        Self {
            emission,
            failing_check: None,
            needs: Vec::new(),
            checks: 0,
            emissions: Cell::new(0),
        }
    }

    pub fn failing_check(self, trial_check: usize) -> Self {
        Self {
            failing_check: Some(trial_check),
            ..self
        }
    }

    pub fn failing_without(mut self, need: DeclarationNeed) -> Self {
        self.needs.push(need);
        self
    }

    fn breaks_a_need(&self, program: &Program) -> bool {
        self.needs.iter().any(|need| need.is_broken_in(program))
    }
}

impl ProgramRun for ScriptedRun {
    fn check(&mut self, program: &Program) -> Result<TypedProgram, Diagnostics> {
        self.checks += 1;
        match self.failing_check {
            Some(failing) if failing == self.checks => Err(Diagnostics::default()),
            _ if self.breaks_a_need(program) => Err(Diagnostics::default()),
            _ => ProgramChecker::check::<EnforcedOwnership>(program),
        }
    }

    fn emit(&self, _typed: &TypedProgram) -> Option<String> {
        self.emissions.set(self.emissions.get() + 1);
        Some(match self.emission {
            Emission::Unchanged => String::new(),
            Emission::DifferentEachTime => self.emissions.get().to_string(),
        })
    }

    fn module_alone(&mut self, _beside: ProgramPosition, _module: &ModulePath) -> Option<Program> {
        None
    }

    fn source_path(&self, _source: SourceId) -> Option<PathBuf> {
        None
    }
}

pub struct NeedlessTypeFixture {
    program: Program,
}

impl NeedlessTypeFixture {
    const MODULE: &str = "fixture";

    pub fn expand(text: &str) -> Self {
        Self::expand_in(PathBuf::from("."), Self::MODULE, text)
    }

    const FIXTURES: &str = "tests/fixtures/lint/needless_type";

    pub fn expand_lint_fixture(name: &str) -> Self {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::FIXTURES);
        let text = std::fs::read_to_string(directory.join(format!("{name}.knv")))
            .expect("the fixture is readable");
        Self::expand_in(directory, name, &text)
    }

    fn expand_in(directory: PathBuf, module: &str, text: &str) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(module, text);
        let program = Expander::new(
            &mut sources,
            ModuleSources::new(directory.clone(), directory),
        )
        .expand(ModulePath::new(module), entry)
        .expect("the source expands");
        Self { program }
    }

    pub fn warning_titles(self, run: ScriptedRun) -> Vec<String> {
        self.warning_titles_at(Some(LintLevel::Warn), run).0
    }

    pub fn warning_titles_at(
        mut self,
        written: Option<LintLevel>,
        mut run: ScriptedRun,
    ) -> (Vec<String>, usize) {
        let declared =
            ProgramChecker::check::<EnforcedOwnership>(&self.program).expect("the source checks");
        let mut programs = [LintedProgram {
            program: &mut self.program,
            declared: &declared,
        }];
        let warnings = NeedlessTypeLint::new(&mut run).warnings(written, &mut programs);
        let titles = warnings
            .into_iter()
            .map(|warning| warning.title().to_string())
            .collect();
        (titles, run.checks)
    }

    pub fn warning_titles_in_two_programs(
        mut self,
        text: &str,
        mut run: ScriptedRun,
    ) -> (Vec<String>, usize) {
        let mut second = Self::expand(text).program;
        let first_checked =
            ProgramChecker::check::<EnforcedOwnership>(&self.program).expect("the source checks");
        let second_checked =
            ProgramChecker::check::<EnforcedOwnership>(&second).expect("the source checks");
        let mut programs = [
            LintedProgram {
                program: &mut self.program,
                declared: &first_checked,
            },
            LintedProgram {
                program: &mut second,
                declared: &second_checked,
            },
        ];
        let titles = NeedlessTypeLint::new(&mut run)
            .warnings(Some(LintLevel::Warn), &mut programs)
            .into_iter()
            .map(|warning| warning.title().to_string())
            .collect();
        (titles, run.checks)
    }
}
