use super::kept_value_reports::KeptValueReports;
use super::part_move_reports::PartMoveReports;
use super::refused_ownership::RefusedOwnership;
use super::verdict::OwnershipVerdict;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{InferredCopies, TypedProgram};

pub(super) struct OwnershipFindings {
    inferred_copies: InferredCopies,
    refusals: Diagnostics,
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
            kept_values: KeptValueReports::default(),
            postponed: Diagnostics::default(),
            part_moves,
            warnings: Diagnostics::default(),
        }
    }

    pub(super) fn with_kept_values(self, kept_values: KeptValueReports) -> Self {
        Self {
            kept_values,
            ..self
        }
    }

    pub(super) fn with_postponed(self, found: Vec<Diagnostic>) -> Self {
        Self {
            postponed: found.into_iter().collect::<Diagnostics>().distinct(),
            ..self
        }
    }

    pub(super) fn with_warnings(self, warnings: Diagnostics) -> Self {
        Self { warnings, ..self }
    }

    pub(super) fn enforced(
        mut self,
        program: &mut TypedProgram,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        if self.refusals.has_errors() {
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
        Ok(OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            kept_values: self.kept_values,
            postponed: self.postponed,
            part_moves: self.part_moves,
        })
    }

    pub(super) fn waived(self, program: &mut TypedProgram) -> InferredCopies {
        program.warnings.extend(self.warnings);
        self.inferred_copies
    }
}
