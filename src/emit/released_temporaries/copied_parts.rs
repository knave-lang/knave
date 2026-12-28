use super::lent_part::LentPart;
use crate::emit::copied_part::CopiedPart;
use crate::emit::lift_placement::LiftPlacement;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::tree_position::TreePosition;
use crate::types::{CopyRules, LentPlaces, Type, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct CopiedParts<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> CopiedParts<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn placement(
        self,
        path: &[&TypedExpr],
        placement: Box<dyn LiftPlacement>,
    ) -> Box<dyn LiftPlacement> {
        match self.copied_type(path) {
            Some(held) => Box::new(CopiedPart::new(TreePosition::along(path), held, placement)),
            None => placement,
        }
    }

    fn copied_type(self, path: &[&TypedExpr]) -> Option<Type> {
        LentPart::at_the_end_of(path)
            .filter(|part| !part.needs_the_borrows_of_its_whole(self.rules))
            .and(path.last())
            .and_then(|part| self.type_of_a_lent_field(part))
            .filter(|held| self.is_plain(held))
    }

    fn type_of_a_lent_field(self, part: &TypedExpr) -> Option<Type> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &part.kind else {
            return None;
        };
        let places = LentPlaces::new(self.rules.program());
        (places.lends_field(&owner.ty, &label.name, &part.ty))
            .then(|| places.declared_field(&owner.ty, &label.name))
            .flatten()
    }

    fn is_plain(self, held: &Type) -> bool {
        let program = self.rules.program();
        CopyRules::new(&program.declarations, &program.generics).is_copy(held)
            && !self.rules.held_borrows().may_hold(held)
    }
}
