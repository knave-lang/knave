use super::borrow_reach::BorrowReach;
use super::owner_rules::OwnerRules;
use super::pattern_reach::PatternReach;
use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::{TypedBinder, TypedPattern};

#[derive(Clone, Copy)]
pub enum BoundNames<'b, 'p> {
    Unbound,
    AlwaysUsed,
    InBlock(&'b TypedBinder, &'b BorrowReach<'b, 'p>),
    Local(&'b TypedBinder),
    Parameter(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl BoundNames<'_, '_> {
    pub fn are_private_with(self, local: BindingId) -> bool {
        matches!(self, Self::InBlock(_, reach) if reach.is_private(local))
    }

    pub fn leave_lasting_values_in_place(self) -> bool {
        matches!(self, Self::Parameter(_) | Self::Pattern(_))
    }

    pub fn end_their_borrows(self, rules: &OwnerRules<'_>, carried: CarriedType) -> bool {
        match self {
            Self::Unbound => true,
            Self::AlwaysUsed => false,
            Self::InBlock(binder, reach) => {
                reach.follow(vec![(binder.binding, carried)]).stays_inside()
                    || Self::ends_its_borrow(rules, binder)
            }
            Self::Local(binder) | Self::Parameter(binder) => Self::ends_its_borrow(rules, binder),
            Self::Pattern(pattern) => PatternReach::new(rules.program())
                .binders(pattern, carried)
                .into_iter()
                .all(|(binder, _)| Self::ends_its_borrow(rules, binder)),
        }
    }

    fn ends_its_borrow(rules: &OwnerRules<'_>, binder: &TypedBinder) -> bool {
        let held = rules.held_borrows();
        !held.may_hold(&binder.ty)
            || !rules.locals().is_used(binder.binding) && !held.drop_may_read(&binder.ty)
    }
}
