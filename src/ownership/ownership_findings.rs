use super::kept_values::KeptValueReports;
use super::loans::{EscapedTemporaries, LabeledSpans};
use super::part_move_reports::PartMoveReports;
use super::refused_ownership::RefusedOwnership;
use super::verdict::OwnershipVerdict;
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, ReturnedTemporaryBorrows, TypedProgram, UnreachedBodies};

pub(super) struct OwnershipFindings {
    inferred_copies: InferredCopies,
    refusals: Diagnostics,
    returned_temporaries: ReturnedTemporaryBorrows,
    kept_values: KeptValueReports,
    postponed: Diagnostics,
    part_moves: PartMoveReports,
    warnings: Diagnostics,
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
            returned_temporaries: ReturnedTemporaryBorrows::default(),
            kept_values: KeptValueReports::default(),
            postponed: Diagnostics::default(),
            part_moves,
            warnings: Diagnostics::default(),
        }
    }

    pub(super) fn with_escaped_temporaries(self, escaped: EscapedTemporaries) -> Self {
        let labeled = LabeledSpans::of(&self.refusals);
        Self {
            returned_temporaries: escaped.unlabeled(&labeled),
            ..self
        }
    }

    pub(super) fn with_kept_values(self, kept_values: KeptValueReports) -> Self {
        Self {
            kept_values,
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
        program.ownership.returned_temporaries = self.returned_temporaries;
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
        program.ownership.returned_temporaries = self.returned_temporaries;
        self.inferred_copies
    }
}
