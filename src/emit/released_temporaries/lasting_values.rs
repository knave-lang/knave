use super::extended_owner::ExtendedOwner;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::PromotedConstants;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct LastingValues<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> LastingValues<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_an_item_of_a_called_closure(self, path: &[&TypedExpr]) -> bool {
        path.split_last().is_some_and(|(temporary, outside)| {
            self.is_an_item(temporary)
                && ExtendedOwner::new(self.rules).is_in_a_called_closure(outside)
        })
    }

    pub fn outlasts_its_borrow(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        self.is_constant(temporary)
            || self.is_an_item_lent_in_place(temporary, path)
            || ExtendedOwner::new(self.rules).ends(path)
    }

    fn is_an_item_lent_in_place(self, temporary: &TypedExpr, path: &[&TypedExpr]) -> bool {
        let is_borrowed =
            matches!(path, [.., lender, _] if matches!(lender.kind, TypedExprKind::Borrow(..)));
        is_borrowed && self.is_an_item(temporary)
    }

    pub fn is_an_item(self, temporary: &TypedExpr) -> bool {
        CalledTemplates::new(self.rules.program(), self.rules.plan()).read_an_item(temporary)
    }

    fn is_constant(self, temporary: &TypedExpr) -> bool {
        let constants = PromotedConstants::new(self.rules.program());
        self.rules.drops_plainly(&temporary.ty) && constants.is_promoted(temporary)
    }
}
