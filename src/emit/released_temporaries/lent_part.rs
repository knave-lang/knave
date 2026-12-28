use crate::emit::followed_borrows::PlaceUse;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::{CarriedIterators, CarriedType};
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct LentPart<'e> {
    part: &'e TypedExpr,
    place_use: PlaceUse,
}

impl<'e> LentPart<'e> {
    pub fn at_the_end_of(path: &[&'e TypedExpr]) -> Option<Self> {
        path.split_last().map(|(part, outer_forms)| Self {
            part,
            place_use: PlaceUse::within(outer_forms),
        })
    }

    pub fn is_borrowed(&self) -> bool {
        self.place_use.lends(self.part)
    }

    pub fn is_moved_out_of_a_dropping_whole(&self, rules: &OwnerRules<'_>) -> bool {
        !self.part.ty.is_reference()
            && PlaceUse::is_a_field(self.part)
            && !rules.drops_plainly(&Self::whole_around(self.part).ty)
    }

    pub fn needs_the_borrows_of_its_whole(&self, rules: &OwnerRules<'_>) -> bool {
        let whole = Self::whole_around(self.part);
        let borrow = CarriedIterators::of(&CarriedType::Whole);
        whole.ty.is_reference() || rules.held_borrows().drop_may_read(&whole.ty, borrow.drop())
    }

    fn whole_around(part: &TypedExpr) -> &TypedExpr {
        match &part.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(whole, _))
            | TypedExprKind::Borrow(_, whole) => Self::whole_around(whole),
            _ => part,
        }
    }
}
