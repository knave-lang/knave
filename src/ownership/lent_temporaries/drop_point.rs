use super::block_locals::BlockLocals;
use super::dropped_temporaries::DroppedTemporaries;
use super::text_references::TextReferences;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

pub(super) struct DropPoint<'b, 'p, 'e> {
    locals: BlockLocals<'b, 'p, 'e>,
    temporaries: DroppedTemporaries<'p>,
    values: Vec<(&'e TypedExpr, WantedSlots)>,
    text: TextReferences,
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
            text: TextReferences::Kept,
        }
    }

    pub(super) fn leaving_as(self, text: TextReferences) -> Self {
        Self { text, ..self }
    }

    pub(super) fn text(&self) -> TextReferences {
        self.text
    }

    pub(super) fn locals(&self) -> &BlockLocals<'b, 'p, 'e> {
        &self.locals
    }

    pub(super) fn values(&self) -> &[(&'e TypedExpr, WantedSlots)] {
        &self.values
    }

    pub(super) fn drops(&self, temporary: &TypedExpr) -> bool {
        !self.locals.bound().owns(temporary) && self.temporaries.include(temporary)
    }
}
