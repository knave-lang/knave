use super::{OwnershipVerdict, PartMoveReports, RefusedOwnership};
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, TypedProgram};

pub struct OwnershipFindings {
    pub inferred_copies: InferredCopies,
    pub refusals: Diagnostics,
    pub final_run_refusals: Diagnostics,
    pub postponed: Diagnostics,
    pub part_moves: PartMoveReports,
    pub warnings: Diagnostics,
}

impl OwnershipFindings {
    pub fn enforced(
        mut self,
        program: &mut TypedProgram,
    ) -> Result<OwnershipVerdict, RefusedOwnership> {
        if self.refusals.has_errors() {
            self.refusals.extend(self.postponed);
            self.refusals.extend(self.part_moves.into_decided());
            self.refusals.extend(self.warnings);
            return Err(RefusedOwnership::new(self.refusals, self.inferred_copies));
        }
        program.warnings.extend(self.warnings);
        program.ownership.final_run_refusals = self.final_run_refusals;
        Ok(OwnershipVerdict {
            inferred_copies: self.inferred_copies,
            postponed: self.postponed,
            part_moves: self.part_moves,
        })
    }

    pub fn waived(self, program: &mut TypedProgram) -> InferredCopies {
        program.warnings.extend(self.warnings);
        self.inferred_copies
    }
}
