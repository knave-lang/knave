use super::block_locals::BlockLocals;
use super::dropped_temporaries::DroppedTemporaries;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

pub(super) struct DropPoint<'b, 'p, 'e> {
    locals: BlockLocals<'b, 'p, 'e>,
    temporaries: DroppedTemporaries<'p>,
    values: Vec<(&'e TypedExpr, WantedSlots)>,
}

impl<'b, 'p, 'e> DropPoint<'b, 'p, 'e> {
    pub(super) fn new(
        locals: BlockLocals<'b, 'p, 'e>,
        temporaries: DroppedTemporaries<'p>,
        values: Vec<(&'e TypedExpr, WantedSlots)>,
    ) -> Self {
        Self {
            locals,
            temporaries,
            values,
        }
    }

    pub(super) fn locals(&self) -> &BlockLocals<'b, 'p, 'e> {
        &self.locals
    }

    pub(super) fn values(&self) -> &[(&'e TypedExpr, WantedSlots)] {
        &self.values
    }

    pub(super) fn drops_all_that_it_encloses(&self) -> bool {
        self.temporaries.are_all() && self.locals.lift_no_let()
    }

    pub(super) fn drops(&self, temporary: &TypedExpr) -> bool {
        !self.locals.bound().owns(temporary) && self.temporaries.include(temporary)
    }
}
