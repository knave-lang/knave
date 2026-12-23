use super::DestructorMoveReports;
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub postponed: Diagnostics,
    pub destructor_moves: DestructorMoveReports,
}

impl From<InferredCopies> for OwnershipVerdict {
    fn from(inferred_copies: InferredCopies) -> Self {
        Self {
            inferred_copies,
            postponed: Diagnostics::default(),
            destructor_moves: DestructorMoveReports::default(),
        }
    }
}
