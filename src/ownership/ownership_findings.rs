use super::part_move_reports::PartMoveReports;
use super::verdict::OwnershipVerdict;
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, TypedProgram};

pub(super) struct OwnershipFindings {
    pub(super) inferred_copies: InferredCopies,
    pub(super) refusals: Diagnostics,
    pub(super) postponed: Diagnostics,
    pub(super) part_moves: PartMoveReports,
    pub(super) warnings: Diagnostics,
}

impl OwnershipFindings {
    pub(super) fn enforced(
        mut self,
        program: &mut TypedProgram,
    ) -> Result<OwnershipVerdict, Diagnostics> {
        if self.refusals.has_errors() {
            self.refusals.extend(self.postponed);
            self.refusals.extend(self.part_moves.into_decided());
            self.refusals.extend(self.warnings);
            return Err(self.refusals);
        }
        program.warnings.extend(self.warnings);
        Ok(OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            postponed: self.postponed,
            part_moves: self.part_moves,
        })
    }

    pub(super) fn waived(self, program: &mut TypedProgram) -> InferredCopies {
        program.warnings.extend(self.warnings);
        self.inferred_copies
    }
}
