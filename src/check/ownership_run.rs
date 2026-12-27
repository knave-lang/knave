use std::marker::PhantomData;

use rustc_hash::FxHashSet;

use super::checked_program::CheckedProgram;
use super::failing_definitions::FailingDefinitions;
use super::refused_check::RefusedCheck;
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
    copied_beside_changes: InferredCopies,
    gate: PhantomData<Gate>,
}

impl<'r, Gate: OwnershipGate> OwnershipRun<'r, Gate> {
    pub(super) fn new(
        program: &'r Program,
        graph: &'r DefinitionGraph<'r>,
        copied_beside_changes: InferredCopies,
    ) -> Self {
        Self {
            program,
            graph,
            copied_beside_changes,
            gate: PhantomData,
        }
    }

    pub(super) fn owned(
        &self,
        checked: CheckedRun,
        inherited: &InheritedRules,
        copied: &InferredCopies,
    ) -> Result<CheckedProgram, RefusedCheck> {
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
            Err(refused) => Err(RefusedCheck {
                failing_definitions: Some(Box::new(FailingDefinitions::of(&program))),
                kept_values: refused.kept_values,
                run: RefusedRun {
                    diagnostics: refused.diagnostics,
                    inferred_copies: refused.inferred_copies,
                    unreached: learned.unreached().clone(),
                },
            }),
        }
    }

    fn judged(
        &self,
        typed: &mut TypedProgram,
        copied: &InferredCopies,
    ) -> Result<(OwnershipVerdict, InstantiationReport), RefusedOwnership> {
        typed.ownership.constants = ConstantEvaluation::of(typed);
        let instantiations = InstantiationReport::of(self.program, self.graph, typed);
        FieldReadSettlement::new(&instantiations, self.program).settle(typed)?;
        let assumed = CopyBoundGenerics::new(typed, &instantiations).under(copied);
        typed.ownership.single_instantiations =
            self.single_instantiations(&instantiations, assumed);
        typed.ownership.copied_beside_changes = self.copied_beside_changes.clone();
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
        let unnameable = std::mem::take(&mut typed.unnameable_types);
        let mut refused = match Gate::verdict(typed, instantiations) {
            Ok(verdict) if unnameable.is_empty() => return Ok(verdict),
            Ok(verdict) => Self::refused(verdict),
            Err(refused) => refused,
        };
        let mut diagnostics = unnameable;
        diagnostics.extend(refused.diagnostics);
        diagnostics.extend(std::mem::take(&mut typed.warnings));
        refused.diagnostics = diagnostics;
        Err(refused)
    }

    fn refused(verdict: OwnershipVerdict) -> RefusedOwnership {
        let mut diagnostics = verdict.postponed;
        diagnostics.extend(verdict.part_moves.into_decided());
        RefusedOwnership {
            diagnostics,
            kept_values: verdict.kept_values,
            inferred_copies: InferredCopies::default(),
        }
    }
}
