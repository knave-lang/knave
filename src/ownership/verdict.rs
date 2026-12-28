use super::postponed_reports::PostponedReports;
use super::{KeptValueReports, PartMoveReports};
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub kept_values: KeptValueReports,
    pub postponed: PostponedReports,
    pub part_moves: PartMoveReports,
    pub in_unreached_functions: Diagnostics,
}

pub struct OwnershipErrors {
    pub kept_values: KeptValueReports,
    pub postponed: PostponedReports,
    pub of_the_latest_run: Diagnostics,
}

impl OwnershipVerdict {
    pub fn take_errors(&mut self) -> OwnershipErrors {
        OwnershipErrors {
            kept_values: std::mem::take(&mut self.kept_values),
            postponed: std::mem::take(&mut self.postponed),
            of_the_latest_run: self.take_errors_of_the_latest_run(),
        }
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
