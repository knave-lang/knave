use super::argument_role::ArgumentRole;
use crate::types::{CopiedOut, TypedArgument, TypedExpr};

pub(super) struct ReceivedCopy;

impl ReceivedCopy {
    pub(super) fn of(
        argument: &TypedArgument,
        role: ArgumentRole,
        indexes_in_place: impl FnOnce(&TypedExpr) -> bool,
    ) -> Option<CopiedOut<'_>> {
        let copied = CopiedOut::of(argument, indexes_in_place)?;
        Some(match copied {
            CopiedOut::CollapsedPlace(place) if role.reads_a_member() => {
                CopiedOut::DereferencedPlace(place)
            }
            other => other,
        })
    }
}
