use super::copied_items::CopiedItems;
use super::lenders::Lenders;
use super::reached_value::ReachedValue;
use super::temporary_drops::TemporaryDrops;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct DroppedTemporaries<'w, 'p> {
    pub lenders: &'w Lenders<'p>,
    pub drops: TemporaryDrops,
}

impl DroppedTemporaries<'_, '_> {
    pub(super) fn lent_whole<'e>(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let gives_a_copied_view =
            self.drops.follow_a_copy() && self.lenders.store_a_view(&value.ty);
        (!gives_a_copied_view).then(|| self.built(value)).flatten()
    }

    pub(super) fn with_the_block<'e>(&self, borrowed: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let drops = self.drops.end_with_the_block() && !borrowed.ty.is_reference();
        drops.then(|| self.built(borrowed)).flatten()
    }

    pub(super) fn around_an_inner_one<'e>(
        &self,
        holder: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        let items = CopiedItems {
            lenders: self.lenders,
        };
        let drops =
            self.drops.drop_around_a_copied_item() && items.read_an_inner_temporary(holder, wanted);
        drops.then(|| self.built(holder)).flatten()
    }

    pub(super) fn with_the_template<'e>(
        &self,
        reference: &'e TypedExpr,
    ) -> Option<ReachedValue<'e>> {
        match &reference.kind {
            TypedExprKind::Borrow(_, value) if self.drops.end_with_the_template() => {
                self.built(value)
            }
            _ => None,
        }
    }

    fn built<'e>(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        (self.lenders.build_a_temporary(value)).then(|| ReachedValue::of(value))
    }
}
