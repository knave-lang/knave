use std::marker::PhantomData;

use rustc_hash::FxHashSet;

use super::checked_program::CheckedProgram;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::ownership::{CopyBoundGenerics, OwnershipGate, OwnershipVerdict, RefusedOwnership};
use crate::types::constants::ConstantEvaluation;
use crate::types::{
    CheckedRun, DefinitionGraph, FieldReadSettlement, GenericId, InferredCopies, InheritedRules,
    InstantiationReport, RefusedRun, SingleInstantiations, TypedProgram, UndecidedGenerics,
};

pub(super) struct OwnershipRun<'r, Gate: OwnershipGate> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    gate: PhantomData<Gate>,
}

impl<'r, Gate: OwnershipGate> OwnershipRun<'r, Gate> {
    pub(super) fn new(program: &'r Program, graph: &'r DefinitionGraph<'r>) -> Self {
        Self {
            program,
            graph,
            gate: PhantomData,
        }
    }

    pub(super) fn owned(
        &self,
        checked: CheckedRun,
        inherited: &InheritedRules,
        copied: &InferredCopies,
    ) -> Result<CheckedProgram, RefusedRun> {
        let CheckedRun {
            mut program,
            learned,
        } = checked;
        match self.judged(&mut program, copied) {
            Ok((ownership, instantiations)) => Ok(CheckedProgram {
                program,
                learned,
                ownership,
                instantiations,
                inherited: inherited.clone(),
            }),
            Err(refused) => Err(RefusedRun {
                diagnostics: refused.diagnostics,
                inferred_copies: refused.inferred_copies,
                unreached: learned.unreached().clone(),
            }),
        }
    }

    fn judged(
        &self,
        typed: &mut TypedProgram,
        copied: &InferredCopies,
    ) -> Result<(OwnershipVerdict, InstantiationReport), RefusedOwnership> {
        let instantiations = InstantiationReport::of(self.program, self.graph, typed);
        FieldReadSettlement::new(&instantiations, self.program).settle(typed)?;
        let assumed = CopyBoundGenerics::new(typed, &instantiations).under(copied);
        typed.ownership.single_instantiations =
            self.single_instantiations(&instantiations, assumed);
        let (constants, problems) = ConstantEvaluation::of(typed);
        typed.ownership.constants = constants;
        typed.deferred_problems.extend(problems);
        let ownership = Self::verdict(typed, &instantiations)?;
        Ok((ownership, instantiations))
    }

    fn single_instantiations(
        &self,
        report: &InstantiationReport,
        assumed: FxHashSet<GenericId>,
    ) -> SingleInstantiations {
        let types = report.one_types();
        let mut undecided = UndecidedGenerics::of(report, self.graph);
        undecided.extend((assumed.into_iter()).filter(|generic| !types.contains_key(generic)));
        SingleInstantiations::new(types, undecided)
    }

    fn verdict(
        typed: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        let mut diagnostics = std::mem::take(&mut typed.deferred_problems);
        let refused = match Gate::verdict(typed, instantiations) {
            Ok(verdict) if diagnostics.is_empty() => return Ok(verdict),
            Ok(verdict) => RefusedOwnership::from(Self::decided_errors(verdict)),
            Err(refused) => refused,
        };
        diagnostics.extend(refused.diagnostics);
        diagnostics.extend(std::mem::take(&mut typed.warnings));
        Err(RefusedOwnership::new(diagnostics, refused.inferred_copies))
    }

    fn decided_errors(verdict: OwnershipVerdict) -> Diagnostics {
        let mut errors = verdict.postponed;
        errors.extend(verdict.part_moves.into_decided());
        errors
    }
}
