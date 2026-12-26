use super::{KeptValueReports, PartMoveReports};
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub kept_values: KeptValueReports,
    pub postponed: Diagnostics,
    pub part_moves: PartMoveReports,
    pub in_unreached_functions: Diagnostics,
}

impl OwnershipVerdict {
    pub fn take_errors_of_the_latest_run(&mut self) -> Diagnostics {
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
