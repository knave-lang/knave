use super::PartMoveReports;
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct OwnershipVerdict {
    pub inferred_copies: InferredCopies,
    pub changed_copies: InferredCopies,
    pub postponed: Diagnostics,
    pub part_moves: PartMoveReports,
}
