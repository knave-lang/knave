use std::marker::PhantomData;

use rustc_hash::FxHashSet;

use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::ownership::{CopyBoundGenerics, OwnershipGate, OwnershipVerdict, RefusedOwnership};
use crate::types::{
    DefinitionGraph, FieldReadSettlement, GenericId, InferredCopies, InstantiationReport,
    SingleInstantiations, TypedProgram, UndecidedGenerics,
};

pub(super) struct OwnershipRun<'r, Gate: OwnershipGate> {
    program: &'r Program,
    graph: &'r DefinitionGraph<'r>,
    copied_beside_changes: InferredCopies,
    gate: PhantomData<Gate>,
}

pub(super) struct OwnedProgram {
    pub(super) program: TypedProgram,
    pub(super) ownership: OwnershipVerdict,
    pub(super) instantiations: InstantiationReport,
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

    pub(super) fn assuming(
        &self,
        copied: &InferredCopies,
        mut typed: TypedProgram,
    ) -> Result<OwnedProgram, RefusedOwnership> {
        let instantiations = InstantiationReport::of(self.program, self.graph, &typed);
        FieldReadSettlement::new(&instantiations, self.program).settle(&mut typed)?;
        let assumed = CopyBoundGenerics::new(&typed, &instantiations).under(copied);
        typed.ownership.single_instantiations =
            self.single_instantiations(&instantiations, assumed);
        typed.ownership.changed_copies = self.copied_beside_changes.clone();
        let ownership = Self::verdict(&mut typed)?;
        Ok(OwnedProgram {
            program: typed,
            ownership,
            instantiations,
        })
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

    fn verdict(typed: &mut TypedProgram) -> Result<OwnershipVerdict, RefusedOwnership> {
        let unnameable = std::mem::take(&mut typed.unnameable_types);
        let refused = match Gate::verdict(typed) {
            Ok(verdict) if unnameable.is_empty() => return Ok(verdict),
            Ok(verdict) => RefusedOwnership::from(Self::decided_errors(verdict)),
            Err(refused) => refused,
        };
        let mut diagnostics = unnameable;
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
