use super::lenders::Lenders;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::owners::LendingExpression;
use crate::types::{ReturnedValues, TypedExpr, TypedExprKind, TypedStructExpr};

pub(super) struct CopiedItems<'w, 'p> {
    pub lenders: &'w Lenders<'p>,
}

impl CopiedItems<'_, '_> {
    pub(super) fn read_an_inner_temporary(&self, holder: &TypedExpr, wanted: &WantedSlots) -> bool {
        self.wanted_items(holder, wanted)
            .into_iter()
            .filter(|(_, wanted)| !wanted.is_empty())
            .any(|(item, wanted)| {
                self.is_read_from_a_temporary(item) || self.read_an_inner_temporary(item, &wanted)
            })
    }

    fn wanted_items<'e>(
        &self,
        holder: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Vec<(&'e TypedExpr, WantedSlots)> {
        if let TypedExprKind::Borrow(_, value) = &holder.kind {
            return vec![(value, wanted.of_the_referent())];
        }
        match self.lenders.sources.of(holder, wanted) {
            Some(sources) => (sources.iter())
                .map(|source| (source.argument(), source.wanted().clone()))
                .collect(),
            None => self.lenders.holders.of(holder, wanted),
        }
    }

    fn is_read_from_a_temporary(&self, item: &TypedExpr) -> bool {
        match &item.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.is_built(owner),
            TypedExprKind::Borrow(_, borrow) => self.borrows_a_temporary(borrow),
            _ if self.is_a_block(item) => self.lends_a_temporary(item),
            _ => item.ty.is_reference() && LendingExpression::new(item).may_lend(),
        }
    }

    fn is_built(&self, owner: &TypedExpr) -> bool {
        match &owner.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Deref(owner) => self.is_built(owner),
            _ => self.lenders.build_a_temporary(owner),
        }
    }

    fn borrows_a_temporary(&self, borrow: &TypedExpr) -> bool {
        matches!(&borrow.kind, TypedExprKind::Borrow(_, value) if self.lenders.build_a_temporary(value))
    }

    fn is_a_block(&self, item: &TypedExpr) -> bool {
        ReturnedValues::new(self.lenders.program)
            .chosen_values(item)
            .is_some()
    }

    fn lends_a_temporary(&self, value: &TypedExpr) -> bool {
        self.borrows_a_temporary(value)
            || LendingExpression::new(value).may_lend()
            || (value.children().into_iter()).any(|child| self.lends_a_temporary(child))
    }
}
