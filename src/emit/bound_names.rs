use super::borrow_reach::BorrowReach;
use super::followed_borrow::FollowedBorrow;
use super::owner_rules::OwnerRules;
use super::pattern_reach::PatternReach;
use crate::ownership::CarriedType;
use crate::types::{TypedBinder, TypedPattern};

#[derive(Clone, Copy)]
pub struct BlockLocal<'b, 'p> {
    pub binder: &'b TypedBinder,
    pub reach: &'b BorrowReach<'b, 'p>,
    pub block_names: &'b BoundNames<'b, 'p>,
}

#[derive(Clone, Copy)]
pub enum BoundNames<'b, 'p> {
    Unbound,
    AlwaysUsed,
    InBlock(BlockLocal<'b, 'p>),
    Local(&'b TypedBinder),
    Parameter(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl<'p> BoundNames<'_, 'p> {
    pub fn leave_lasting_values_in_place(self) -> bool {
        matches!(self, Self::Parameter(_) | Self::Pattern(_))
    }

    pub fn end(self, rules: &OwnerRules<'p>, mut borrow: FollowedBorrow<'_, 'p>) -> bool {
        match self {
            Self::Unbound => borrow.is_in_place(),
            Self::AlwaysUsed => borrow.has_ended(),
            Self::InBlock(BlockLocal {
                binder,
                reach,
                block_names,
            }) => {
                borrow.leave_the_body(reach, |carried| reach.follow(vec![(binder, carried)]));
                borrow.has_ended() || block_names.end(rules, borrow)
            }
            Self::Local(binder) | Self::Parameter(binder) => {
                borrow.has_ended() || borrow.is_in_place() && Self::ends_its_borrow(rules, binder)
            }
            Self::Pattern(pattern) => {
                borrow.is_in_place()
                    && PatternReach::new(rules.program())
                        .binders(pattern, borrow.into_carried())
                        .into_iter()
                        .all(|(binder, _)| Self::ends_its_borrow(rules, binder))
            }
        }
    }

    pub fn keep_inside(self, value: CarriedType) -> bool {
        let Self::InBlock(local) = self else {
            return false;
        };
        let places = local.reach.follow(vec![(local.binder, value)]);
        places.stay_inside()
            || places.stores.are_empty() && local.block_names.keep_inside(places.value)
    }

    fn ends_its_borrow(rules: &OwnerRules<'_>, binder: &TypedBinder) -> bool {
        let held = rules.held_borrows();
        !held.may_hold(&binder.ty)
            || !rules.locals().is_used(binder.binding) && !held.drop_may_read(&binder.ty)
    }
}
