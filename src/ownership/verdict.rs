use super::PartMoveReports;
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub kept_values: Diagnostics,
    pub postponed: Diagnostics,
    pub part_moves: PartMoveReports,
}

impl From<InferredCopies> for OwnershipVerdict {
    fn from(inferred_copies: InferredCopies) -> Self {
        Self {
            inferred_copies,
            kept_values: Diagnostics::default(),
            postponed: Diagnostics::default(),
            part_moves: PartMoveReports::default(),
        }
    }
}
