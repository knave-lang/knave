use rustc_hash::FxHashSet;

use super::kept_values::KeptValueReports;
use super::part_move_reports::PartMoveReports;
use super::postponed_reports::PostponedReports;
use super::refused_ownership::RefusedOwnership;
use super::verdict::OwnershipVerdict;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, TypedProgram, UnreachedBodies};

pub(super) struct OwnershipFindings {
    inferred_copies: InferredCopies,
    refusals: Diagnostics,
    kept_values: KeptValueReports,
    postponed: PostponedReports,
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
            kept_values: KeptValueReports::default(),
            postponed: PostponedReports::default(),
            part_moves,
            warnings: Diagnostics::default(),
            kept_arm_binders: FxHashSet::default(),
        }
    }

    pub(super) fn with_kept_values(self, kept_values: KeptValueReports) -> Self {
        Self {
            kept_values,
            ..self
        }
    }

    pub(super) fn with_postponed(self, postponed: PostponedReports) -> Self {
        Self { postponed, ..self }
    }

    pub(super) fn with_warnings(self, warnings: Diagnostics) -> Self {
        Self { warnings, ..self }
    }

    pub(super) fn with_kept_arm_binders(self, binders: FxHashSet<BindingId>) -> Self {
        Self {
            kept_arm_binders: binders,
            ..self
        }
    }

    pub(super) fn enforced(
        mut self,
        program: &mut TypedProgram,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        let unreached = Self::refusals_in_unreached_functions(&mut self.refusals, program);
        if self.refusals.has_errors() {
            self.refusals.extend(unreached);
            self.refusals.extend(self.postponed.until_confirmed);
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

    pub(super) fn waived(self, program: &mut TypedProgram) -> InferredCopies {
        program.warnings.extend(self.warnings);
        program.ownership.lasting_lenders.arm_binders = self.kept_arm_binders;
        self.inferred_copies
    }
}
