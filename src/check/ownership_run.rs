use std::marker::PhantomData;

use rustc_hash::FxHashSet;

use super::checked_program::CheckedProgram;
use super::failing_definitions::FailingDefinitions;
use super::refused_check::RefusedCheck;
use super::refused_typing::RefusedTyping;
use crate::expand::Program;
use crate::ownership::{CopyBoundGenerics, DecidedErrors, OwnershipGate, OwnershipVerdict};
use crate::types::constants::ConstantEvaluation;
use crate::types::literal_ranges::LiteralMisfits;
use crate::types::{
    CheckedRun, DefinitionGraph, FieldReadSettlement, GenericId, InferredCopies, InheritedRules,
    InstantiationReport, OriginSearch, Pinning, RefusedRun, SingleInstantiations, TypedProgram,
    UndecidedGenerics,
};

pub(super) struct OwnershipRun<'r, Gate: OwnershipGate> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    pinning: &'r Pinning,
    gate: PhantomData<Gate>,
}

impl<'r, Gate: OwnershipGate> OwnershipRun<'r, Gate> {
    pub(super) fn new(
        program: &'r Program,
        graph: &'r DefinitionGraph<'r>,
        pinning: &'r Pinning,
    ) -> Self {
        Self {
            program,
            graph,
            pinning,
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
            Ok((ownership, instantiations)) => RefusedCheck::unless_owned(CheckedProgram {
                program,
                learned,
                ownership,
                instantiations,
                inherited: inherited.clone(),
            }),
            Err(DecidedErrors {
                diagnostics,
                kept_values,
            }) => Err(RefusedCheck::Typing(RefusedTyping {
                failing_definitions: Some(Box::new(FailingDefinitions::of(&program))),
                kept_values,
                run: RefusedRun {
                    diagnostics,
                    unreached: learned.unreached().clone(),
                },
            })),
        }
    }

    fn judged(
        &self,
        typed: &mut TypedProgram,
        copied: &InferredCopies,
    ) -> Result<(OwnershipVerdict, InstantiationReport), DecidedErrors> {
        typed.ownership.constants = ConstantEvaluation::of(typed);
        let instantiations = InstantiationReport::of(self.program, self.graph, typed);
        FieldReadSettlement::new(&instantiations, self.program).settle(typed)?;
        let misfits = LiteralMisfits::of(&instantiations, typed);
        misfits.reported(|| OriginSearch::new(self.program, self.graph, typed))?;
        let assumed = CopyBoundGenerics::new(typed, &instantiations).under(copied);
        typed.ownership.single_instantiations =
            self.single_instantiations(&instantiations, assumed);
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
            .with_pinned(self.pinning.pins().keys().copied().collect())
    }

    fn verdict(
        typed: &mut TypedProgram,
        instantiations: &InstantiationReport,
    ) -> Result<OwnershipVerdict, DecidedErrors> {
        let mut unnameable = std::mem::take(&mut typed.unnameable_types);
        let verdict = Gate::verdict(typed, instantiations);
        if unnameable.is_empty() {
            return Ok(verdict);
        }
        let decided = verdict.into_decided_errors();
        unnameable.extend(decided.diagnostics);
        unnameable.extend(std::mem::take(&mut typed.warnings));
        Err(DecidedErrors {
            diagnostics: unnameable,
            kept_values: decided.kept_values,
        })
    }
}
