use super::{KeptValueReports, PartMoveReports};
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub refusals: Diagnostics,
    pub kept_values: KeptValueReports,
    pub postponed: Diagnostics,
    pub part_moves: PartMoveReports,
    pub in_unreached_functions: Diagnostics,
}

pub struct OwnershipErrors {
    pub refusals: Diagnostics,
    pub kept_values: KeptValueReports,
    pub postponed: Diagnostics,
    pub of_the_latest_run: Diagnostics,
}

impl OwnershipVerdict {
    pub fn is_refused(&self) -> bool {
        self.refusals.has_errors()
    }

    pub fn take_errors(&mut self) -> OwnershipErrors {
        OwnershipErrors {
            refusals: std::mem::take(&mut self.refusals),
            kept_values: std::mem::take(&mut self.kept_values),
            postponed: std::mem::take(&mut self.postponed),
            of_the_latest_run: self.take_errors_of_the_latest_run(),
        }
    }

    pub fn into_decided_errors(self) -> (Diagnostics, KeptValueReports) {
        let mut errors = self.refusals;
        errors.extend(self.postponed);
        errors.extend(self.part_moves.into_decided());
        errors.extend(self.in_unreached_functions);
        (errors, self.kept_values)
    }

    fn take_errors_of_the_latest_run(&mut self) -> Diagnostics {
        let mut errors = std::mem::take(&mut self.part_moves).into_all();
        errors.extend(std::mem::take(&mut self.in_unreached_functions));
        errors
    }
}

impl From<InferredCopies> for OwnershipVerdict {
    fn from(inferred_copies: InferredCopies) -> Self {
        Self {
            inferred_copies,
            ..Self::default()
        }
    }
}
