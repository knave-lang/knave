use std::cell::Cell;
use std::path::{Path, PathBuf};

use super::declaration_need::DeclarationNeed;
use super::linted_program::LintedProgram;
use super::needless_derive_lint::NeedlessDeriveLint;
use super::needless_derive_trial::NeedlessDeriveTrial;
use super::needless_type_lint::NeedlessTypeLint;
use super::program_position::ProgramPosition;
use super::program_run::ProgramRun;
use super::removal_trial::{RemovalTrial, TrialVerdict};
use crate::check::ProgramChecker;
use crate::core::{BindingId, ItemKind, ModulePath, StructDerives};
use crate::diagnostic::Diagnostics;
use crate::expand::{Expander, Program};
use crate::modules::ModuleSources;
use crate::ownership::EnforcedOwnership;
use crate::project::LintLevel;
use crate::run::MacroInterpreter;
use crate::source::{SourceId, SourceMap};
use crate::types::{BodyFailures, TypedProgram};

#[derive(Clone, Copy)]
pub enum Emission {
    Unchanged,
    DifferentEachTime,
    DeriveLinesDifferEachTime,
}

pub struct ScriptedRun {
    emission: Emission,
    failing_check: Option<usize>,
    needs: Vec<DeclarationNeed>,
    checks: usize,
    emissions: Cell<usize>,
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

    fn failing_alone(&self, program: &Program, functions: &[BindingId]) -> Vec<BindingId> {
        BodyFailures::of(program).among(functions)
    }

    fn emit(&self, _typed: &TypedProgram) -> Option<String> {
        self.emissions.set(self.emissions.get() + 1);
        Some(match self.emission {
            Emission::Unchanged => String::new(),
            Emission::DifferentEachTime => self.emissions.get().to_string(),
            Emission::DeriveLinesDifferEachTime => {
                let derived = self.emissions.get().to_string();
                format!("{}\nstruct Badge;", StructDerives::attribute(&[&derived]))
            }
        })
    }

    fn module_alone(&mut self, _beside: ProgramPosition, _module: &ModulePath) -> Option<Program> {
        None
    }

    fn source_path(&self, _source: SourceId) -> Option<PathBuf> {
        None
    }
}

pub struct TrialLintFixture {
    program: Program,
}

impl TrialLintFixture {
    pub const MODULE: &str = "fixture";

    pub fn expand(text: &str) -> Self {
        Self::expand_in(PathBuf::from("."), Self::MODULE, text)
    }

    pub fn failing_alone(declarations: usize) -> Self {
        let mut text = String::from(
            "(defenum failure (number (parse-error int)) (flag (parse-error bool)))\n",
        );
        for index in 0..declarations {
            text.push_str(&format!(
                "(type read-{index} (fn ((ref str)) (result int failure)))
(defn read-{index} (text)
  (let (flag (try (the (result bool (parse-error bool)) (parse text)))
        number (try (the (result int (parse-error int)) (parse text))))
    (ok (if flag number 0))))\n"
            ));
        }
        text.push_str("(defn main () (println (unwrap-ok (read-0 \"1\"))))\n");
        Self::expand(&text)
    }

    const NEEDLESS_TYPE_FIXTURES: &str = "tests/fixtures/lint/needless_type";

    pub fn expand_needless_type_fixture(name: &str) -> Self {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::NEEDLESS_TYPE_FIXTURES);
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
            &MacroInterpreter,
        )
        .expand(ModulePath::new(module), entry)
        .expect("the source expands");
        Self { program }
    }

    pub fn type_warning_titles(self, run: ScriptedRun) -> Vec<String> {
        self.type_warning_titles_at(Some(LintLevel::Warn), run).0
    }

    pub fn type_warning_titles_at(
        self,
        written: Option<LintLevel>,
        run: ScriptedRun,
    ) -> (Vec<String>, usize) {
        self.titles_of(run, |run, programs| {
            NeedlessTypeLint::new(run).warnings(written, programs)
        })
    }

    pub fn derive_warning_titles_at(
        self,
        written: Option<LintLevel>,
        run: ScriptedRun,
    ) -> (Vec<String>, usize) {
        self.titles_of(run, |run, programs| {
            NeedlessDeriveLint::new(run).warnings(written, programs)
        })
    }

    pub fn derive_trial_rejection(mut self, mut run: ScriptedRun) -> Option<Vec<String>> {
        let declared =
            ProgramChecker::check::<EnforcedOwnership>(&self.program).expect("the source checks");
        let targets = self.derive_targets();
        let bindings = self.program.bindings.clone();
        let mut trial = NeedlessDeriveTrial::new(&mut run, &mut self.program, &declared);
        match trial.verdict(&targets) {
            TrialVerdict::Kept(()) => None,
            TrialVerdict::Rejected(culprits) => Some(
                culprits
                    .into_iter()
                    .map(|culprit| bindings.get(culprit).name().to_string())
                    .collect(),
            ),
        }
    }

    fn derive_targets(&self) -> Vec<BindingId> {
        self.program
            .project_modules()
            .flat_map(|module| &module.items)
            .filter_map(|item| match item.kind {
                ItemKind::Derive(target, _, _) => Some(target),
                _ => None,
            })
            .collect()
    }

    fn titles_of(
        mut self,
        mut run: ScriptedRun,
        lint: impl FnOnce(&mut ScriptedRun, &mut [LintedProgram<'_>]) -> Diagnostics,
    ) -> (Vec<String>, usize) {
        let declared =
            ProgramChecker::check::<EnforcedOwnership>(&self.program).expect("the source checks");
        let mut programs = [LintedProgram {
            program: &mut self.program,
            declared: &declared,
        }];
        let titles = lint(&mut run, &mut programs)
            .into_iter()
            .map(|warning| warning.title().to_string())
            .collect();
        (titles, run.checks)
    }

    pub fn type_warning_titles_in_two_programs(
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
