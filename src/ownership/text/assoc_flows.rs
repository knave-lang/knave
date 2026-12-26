use super::path_slots::PathSlots;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::walk_context::WalkContext;
use crate::types::{AccessPath, TypedExpr};

type AssociatedText<'v> = (&'v AccessPath, &'v [TextValue], &'v TextValue);

pub struct AssocFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    assoc: &'c TypedExpr,
}

impl<'c, 'w, 'p> AssocFlows<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, assoc: &'c TypedExpr) -> Self {
        Self { context, assoc }
    }

    pub fn value(self, base: &TextValue, (path, keys, item): AssociatedText<'_>) -> TextValue {
        let result = Slot::from(SlotOwner::Value(self.assoc.span));
        self.context.receive(&result, base);
        for (slot, placed) in PathSlots::new(path, keys).placements(result.clone(), item) {
            self.context.receive(&slot, placed);
        }
        let read = TextRead {
            ty: &self.assoc.ty,
            span: self.assoc.span,
            transfer: Transfer::Move,
        };
        self.context.read(&result, read)
    }
}
