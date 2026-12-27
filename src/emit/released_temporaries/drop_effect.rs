use crate::emit::carried_step::PlaceUse;
use crate::emit::owner_rules::OwnerRules;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct DropEffect<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> DropEffect<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_absent_from(self, temporary: &TypedExpr) -> bool {
        !self.may_follow(temporary, PlaceUse::Read)
    }

    pub fn parts_with_one(self, temporary: &TypedExpr) -> impl Iterator<Item = &TypedExpr> {
        (temporary.children().into_iter())
            .filter(|part| !part.is_place() && !matches!(part.kind, TypedExprKind::Leaf(_)))
            .filter(move |part| self.may_follow(part, PlaceUse::of_a_part(temporary)))
    }

    fn may_follow(self, temporary: &TypedExpr, place_use: PlaceUse) -> bool {
        !self.rules.drops_plainly(&temporary.ty) || self.is_lent_by(temporary, place_use)
    }

    fn is_lent_by(self, temporary: &TypedExpr, place_use: PlaceUse) -> bool {
        (place_use.lends(temporary) || self.rules.program().type_holds_borrow(&temporary.ty))
            && self.parts_with_one(temporary).next().is_some()
    }
}
