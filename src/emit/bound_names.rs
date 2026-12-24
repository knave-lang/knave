use super::borrow_reach::BorrowReach;
use super::owner_rules::OwnerRules;
use super::pattern_reach::PatternReach;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedPattern};

#[derive(Clone, Copy)]
pub enum BoundNames<'b> {
    Unbound,
    Private(&'b BorrowReach),
    AlwaysUsed,
    Local(&'b TypedBinder),
    Parameter(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl BoundNames<'_> {
    pub fn are_private_with(self, local: BindingId) -> bool {
        matches!(self, Self::Private(reach) if reach.is_private(local))
    }

    pub fn leave_lasting_values_in_place(self) -> bool {
        matches!(self, Self::Parameter(_) | Self::Pattern(_))
    }

    pub fn end_their_borrows(self, rules: &OwnerRules<'_>, path: &[&TypedExpr]) -> bool {
        match self {
            Self::Unbound | Self::Private(_) => true,
            Self::AlwaysUsed => false,
            Self::Local(binder) | Self::Parameter(binder) => Self::ends_its_borrow(rules, binder),
            Self::Pattern(pattern) => PatternReach::new(rules)
                .binders(pattern, path)
                .into_iter()
                .all(|binder| Self::ends_its_borrow(rules, binder)),
        }
    }

    fn ends_its_borrow(rules: &OwnerRules<'_>, binder: &TypedBinder) -> bool {
        let held = rules.held_borrows();
        !held.may_hold(&binder.ty)
            || !rules.locals().is_used(binder.binding) && !held.drop_may_read(&binder.ty)
    }
}
