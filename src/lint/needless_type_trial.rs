use std::borrow::Borrow;
use std::mem;

use rustc_hash::FxHashMap;

use super::dirty_census::DirtyCensus;
use super::by_value_signature::ByValueSignature;
use super::by_value_signatures::ByValueSignatures;
use super::declaration_edits::DeclarationEdits;
use super::declared_functions::DeclaredFunctions;
use super::function_declaration::FunctionDeclaration;
use super::program_run::ProgramRun;
use super::removal_trial::{RemovalTrial, TrialVerdict};
use super::trial_face::TrialFace;
use crate::core::{BindingId, CoreModule, ItemKind};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::TypedProgram;

pub type ByValueRewrites = FxHashMap<BindingId, ByValueSignature>;

pub struct NeedlessTypeTrial<'r, Run: ProgramRun> {
    run: &'r mut Run,
    program: TrialProgram<'r>,
    declared: TrialFace<&'r TypedProgram>,
    census: Option<DirtyCensus>,
}

impl<'r, Run: ProgramRun> NeedlessTypeTrial<'r, Run> {
    pub fn new(run: &'r mut Run, program: &'r mut Program, declared: &'r TypedProgram) -> Self {
        let program = TrialProgram::new(program);
        let declared = TrialFace::new(declared, &program.definitions);
        Self {
            run,
            program,
            declared,
            census: None,
        }
    }

    fn face_of(&mut self, modules: Vec<CoreModule>) -> Result<TrialFace, Diagnostics> {
        self.program
            .checked_with(modules, &mut *self.run)
            .map(|typed| TrialFace::new(typed, &self.program.definitions))
    }

    fn record_dirty(&mut self, stripped: &mut TrialFace, removed: &[BindingId], by_value: bool) {
        if self.census.is_none() {
            let rust = self.declared.rust(&*self.run).clone();
            let threshold = self.program.program.bindings.written_count();
            self.census = Some(DirtyCensus::new(self.declared.typed(), rust, threshold));
            let written = self.program.written.clone();
            if let Ok(mut control) = self.face_of(written) {
                let rust = control.rust(&*self.run).clone();
                let census = self.census.as_mut().expect("census built above");
                eprintln!("CONTROL {}", census.line(control.typed(), rust, &[], false));
            }
        }
        eprintln!("STAGE\temit");
        let rust = stripped.rust(&*self.run).clone();
        eprintln!("STAGE\tcensus");
        let census = self.census.as_mut().expect("census built above");
        eprintln!("{}", census.line(stripped.typed(), rust, removed, by_value));
    }

    fn rewrites_for(&self, inferred: &TypedProgram, removed: &[BindingId]) -> ByValueRewrites {
        let signatures = ByValueSignatures::new(self.declared.typed(), inferred);
        self.program
            .declarations
            .iter()
            .filter(|declaration| removed.contains(&declaration.function))
            .filter_map(|declaration| {
                let rewrite = signatures.rewritten(declaration)?;
                Some((declaration.function, rewrite))
            })
            .collect()
    }

    fn by_value_verdict(
        &mut self,
        stripped: &mut TrialFace,
        rewrites: ByValueRewrites,
        removed: &[BindingId],
    ) -> TrialVerdict<ByValueRewrites> {
        let modules = DeclarationEdits::new(&self.program.written).passing_by_value(&rewrites);
        let Ok(mut expected) = self.face_of(modules) else {
            return TrialVerdict::Rejected(Vec::new());
        };
        let comparison = FaceComparison::new(&*self.run, &self.program.definitions);
        comparison
            .verdict(&mut expected, stripped, removed)
            .keeping(rewrites)
    }
}

impl<Run: ProgramRun> RemovalTrial for NeedlessTypeTrial<'_, Run> {
    type Kept = ByValueRewrites;

    fn verdict(&mut self, removed: &[BindingId]) -> TrialVerdict<ByValueRewrites> {
        let verdict = self.census_verdict(removed);
        if let (TrialVerdict::Kept(_), Some(census)) = (&verdict, self.census.as_mut()) {
            census.accept_observed();
            eprintln!("KEPT\tremoved={}", removed.len());
        }
        verdict
    }
}

impl<Run: ProgramRun> NeedlessTypeTrial<'_, Run> {
    fn census_verdict(&mut self, removed: &[BindingId]) -> TrialVerdict<ByValueRewrites> {
        let modules = DeclarationEdits::new(&self.program.written).without(removed);
        let mut stripped = match self.face_of(modules) {
            Ok(stripped) => stripped,
            Err(errors) => {
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|time| time.as_millis())
                    .unwrap_or_default();
                eprintln!("FAIL\tms={millis}\tremoved={}\terrors={}", removed.len(), errors.into_iter().count());
                return TrialVerdict::Rejected(self.program.holding(&errors, removed));
            }
        };
        let rewrites = self.rewrites_for(stripped.typed(), removed);
        self.record_dirty(&mut stripped, removed, !rewrites.is_empty());
        eprintln!("STAGE\tcompare");
        if !rewrites.is_empty() {
            return self.by_value_verdict(&mut stripped, rewrites, removed);
        }
        let comparison = FaceComparison::new(&*self.run, &self.program.definitions);
        comparison
            .verdict(&mut self.declared, &mut stripped, removed)
            .keeping(rewrites)
    }
}

struct TrialProgram<'p> {
    program: &'p mut Program,
    written: Vec<CoreModule>,
    definitions: Vec<BindingId>,
    declarations: Vec<FunctionDeclaration>,
}

impl<'p> TrialProgram<'p> {
    fn new(program: &'p mut Program) -> Self {
        let written = program.modules.clone();
        let definitions = program
            .project_modules()
            .flat_map(CoreModule::definitions)
            .map(|(binding, _)| binding)
            .collect();
        let declarations = DeclaredFunctions::new(program).candidates();
        Self {
            program,
            written,
            definitions,
            declarations,
        }
    }

    fn checked_with(
        &mut self,
        modules: Vec<CoreModule>,
        run: &mut impl ProgramRun,
    ) -> Result<TypedProgram, Diagnostics> {
        let written = mem::replace(&mut self.program.modules, modules);
        let typed = run.check(self.program);
        self.program.modules = written;
        typed
    }

    fn holding(&self, errors: &Diagnostics, removed: &[BindingId]) -> Vec<BindingId> {
        self.written
            .iter()
            .flat_map(|module| &module.items)
            .filter_map(|item| match &item.kind {
                ItemKind::Def(function, _) if removed.contains(function) => {
                    Some((*function, item.span))
                }
                _ => None,
            })
            .filter(|(_, span)| {
                errors
                    .into_iter()
                    .flat_map(|error| error.labels())
                    .any(|label| span.contains(label.span()))
            })
            .map(|(function, _)| function)
            .collect()
    }
}

struct FaceComparison<'a, Run: ProgramRun> {
    run: &'a Run,
    definitions: &'a [BindingId],
}

impl<'a, Run: ProgramRun> FaceComparison<'a, Run> {
    fn new(run: &'a Run, definitions: &'a [BindingId]) -> Self {
        Self { run, definitions }
    }

    fn verdict(
        &self,
        expected: &mut TrialFace<impl Borrow<TypedProgram>>,
        stripped: &mut TrialFace,
        removed: &[BindingId],
    ) -> TrialVerdict<()> {
        let changed = expected.changed_signatures(stripped, self.definitions);
        if !changed.is_empty() {
            return TrialVerdict::Rejected(
                changed
                    .into_iter()
                    .filter(|function| removed.contains(function))
                    .collect(),
            );
        }
        if expected.rust(self.run) == stripped.rust(self.run) {
            TrialVerdict::Kept(())
        } else {
            TrialVerdict::Rejected(Vec::new())
        }
    }
}
