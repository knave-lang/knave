use rustc_hash::FxHashSet;

use super::kept_values::KeptValueReports;
use super::part_move_reports::PartMoveReports;
use super::refused_ownership::RefusedOwnership;
use super::verdict::OwnershipVerdict;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, TypedProgram, UnreachedBodies};

#[derive(Default)]
pub(super) struct OwnershipFindings {
    inferred_copies: InferredCopies,
    missing_copies: InferredCopies,
    refusals: Diagnostics,
    kept_values: KeptValueReports,
    postponed: Diagnostics,
    part_moves: PartMoveReports,
    warnings: Diagnostics,
    kept_arm_binders: FxHashSet<BindingId>,
}

impl OwnershipFindings {
    pub(super) fn new(
        refusals: Diagnostics,
        inferred_copies: InferredCopies,
        part_moves: PartMoveReports,
    ) -> Self {
        Self {
            inferred_copies,
            refusals,
            part_moves,
            ..Self::default()
        }
    }

    pub(super) fn of_missing_copies(missing_copies: InferredCopies) -> Self {
        Self {
            missing_copies,
            ..Self::default()
        }
    }

    pub(super) fn with_kept(
        self,
        kept_values: KeptValueReports,
        kept_arm_binders: FxHashSet<BindingId>,
    ) -> Self {
        Self {
            kept_values,
            kept_arm_binders,
            ..self
        }
    }

    pub(super) fn with_postponed(self, postponed: Diagnostics) -> Self {
        Self { postponed, ..self }
    }

    pub(super) fn with_warnings(self, warnings: Diagnostics) -> Self {
        Self { warnings, ..self }
    }

    pub(super) fn enforced(
        mut self,
        program: &mut TypedProgram,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        let unreached = Self::refusals_in_unreached_functions(&mut self.refusals, program);
        if self.refusals.has_errors() {
            self.refusals.extend(unreached);
            self.refusals.extend(self.postponed);
            self.refusals.extend(self.part_moves.into_decided());
            self.refusals.extend(self.warnings);
            return Err(RefusedOwnership {
                diagnostics: self.refusals,
                kept_values: self.kept_values,
                inferred_copies: self.inferred_copies,
            });
        }
        program.warnings.extend(self.warnings);
        program.ownership.lasting_lenders.arm_binders = self.kept_arm_binders;
        Ok(OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            missing_copies: self.missing_copies,
            kept_values: self.kept_values,
            postponed: self.postponed,
            part_moves: self.part_moves,
            in_unreached_functions: unreached,
        })
    }

    fn refusals_in_unreached_functions(
        refusals: &mut Diagnostics,
        program: &TypedProgram,
    ) -> Diagnostics {
        if refusals.is_empty() {
            return Diagnostics::default();
        }
        UnreachedBodies::of(program).take_errors_from(refusals)
    }

    pub(super) fn waived(self, program: &mut TypedProgram) -> OwnershipVerdict {
        program.warnings.extend(self.warnings);
        program.ownership.lasting_lenders.arm_binders = self.kept_arm_binders;
        OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            missing_copies: self.missing_copies,
            ..OwnershipVerdict::default()
        }
    }
}
