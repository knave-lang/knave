use super::followed_borrow::FollowedBorrow;
use crate::emit::followed_borrows::BorrowReach;
use crate::emit::followed_borrows::PatternReach;
use crate::emit::local_regions::LocalRegions;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::{CarriedIterators, CarriedType};
use crate::types::{TypedBinder, TypedExpr, TypedPattern};

#[derive(Clone, Copy)]
pub struct BlockLocal<'b, 'p> {
    pub binder: &'b TypedBinder,
    pub reach: &'b BorrowReach<'b, 'p>,
    pub block_names: &'b BoundNames<'b, 'p>,
}

impl<'p> BlockLocal<'_, 'p> {
    fn ends(self, rules: &OwnerRules<'p>, mut borrow: FollowedBorrow<'_, 'p>) -> bool {
        borrow.leave_the_body(self.reach, |carried| {
            self.reach.follow(vec![(self.binder, carried)])
        });
        borrow.has_ended() || self.block_names.end(rules, borrow)
    }
}

#[derive(Clone, Copy)]
pub enum BoundNames<'b, 'p> {
    Unbound,
    NextIteration,
    EndOfBlock,
    LoopResult,
    AlwaysUsed,
    KeptWithEachTemporary,
    InBlock(BlockLocal<'b, 'p>),
    Local(&'b TypedBinder),
    Parameter(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl<'p> BoundNames<'_, 'p> {
    pub fn are_a_local(self) -> bool {
        matches!(self, Self::Local(_))
    }

    pub fn keep_each_temporary(self) -> bool {
        matches!(self, Self::KeptWithEachTemporary)
    }

    pub fn leave_lasting_values_in_place(self) -> bool {
        matches!(self, Self::Parameter(_) | Self::Pattern(_))
    }

    pub fn without_early_release(self) -> Option<Self> {
        let are_left_in_place = matches!(
            self,
            Self::NextIteration | Self::LoopResult | Self::Parameter(_) | Self::Pattern(_)
        );
        (!are_left_in_place).then_some(Self::KeptWithEachTemporary)
    }

    pub fn end_with(self, value: &TypedExpr) -> bool {
        match self {
            Self::EndOfBlock | Self::LoopResult => true,
            Self::Local(binder) | Self::Parameter(binder) => {
                value.ty.is_reference() && !binder.ty.is_reference()
            }
            _ => false,
        }
    }

    pub fn end(self, rules: &OwnerRules<'p>, borrow: FollowedBorrow<'_, 'p>) -> bool {
        match self {
            Self::Unbound | Self::NextIteration | Self::EndOfBlock | Self::LoopResult => {
                borrow.is_in_place()
            }
            Self::AlwaysUsed | Self::KeptWithEachTemporary => borrow.has_ended(),
            Self::InBlock(local) => local.ends(rules, borrow),
            Self::Local(binder) | Self::Parameter(binder) => {
                Self::end_in_the_name(rules, binder, borrow)
            }
            Self::Pattern(pattern) => Self::end_in_the_pattern(rules, pattern, borrow),
        }
    }

    fn end_in_the_name(
        rules: &OwnerRules<'p>,
        binder: &TypedBinder,
        borrow: FollowedBorrow<'_, 'p>,
    ) -> bool {
        borrow.has_ended()
            || borrow.is_in_place() && Self::ends_its_borrow(rules, binder, &borrow.into_carried())
    }

    fn end_in_the_pattern(
        rules: &OwnerRules<'p>,
        pattern: &TypedPattern,
        borrow: FollowedBorrow<'_, 'p>,
    ) -> bool {
        borrow.is_in_place()
            && PatternReach::new(rules.program())
                .binders(pattern, borrow.into_carried())
                .into_iter()
                .all(|(binder, carried)| Self::ends_its_borrow(rules, binder, &carried))
    }

    pub fn keep_inside(self, value: CarriedType) -> bool {
        let Self::InBlock(local) = self else {
            return false;
        };
        let places = local.reach.follow(vec![(local.binder, value)]);
        places.stay_inside()
            || places.stores.are_empty() && local.block_names.keep_inside(places.value)
    }

    fn ends_its_borrow(
        rules: &OwnerRules<'_>,
        binder: &TypedBinder,
        carried: &CarriedType,
    ) -> bool {
        let held = rules.held_borrows();
        !held.may_hold(&binder.ty)
            || !LocalRegions::new(rules).need_the_first_value(binder.binding)
                && !held.drop_may_read(&binder.ty, CarriedIterators::of(carried).drop())
    }
}
