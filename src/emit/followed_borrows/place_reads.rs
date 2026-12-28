use super::carried_step::PlaceUse;
use crate::core::FieldLabel;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::types::{LentPlaces, Type, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct PlaceReads<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> PlaceReads<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn read_a_place(self, value: &TypedExpr) -> bool {
        PlaceUse::is_a_field(value) || self.read_an_item(value)
    }

    pub fn read_an_item(self, value: &TypedExpr) -> bool {
        CalledTemplates::new(self.rules.program(), self.rules.plan()).read_an_item(value)
    }

    pub fn lend_a_field(self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => self
                .lent_places()
                .lends_field(&owner.ty, &label.name, &value.ty),
            _ => false,
        }
    }

    pub fn references_that_rust_leaves_out(self, value: &TypedExpr) -> usize {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if !self.lend_a_field(value) =>
            {
                self.references_beyond_the_declared_field(&value.ty, (owner, label))
            }
            _ => 0,
        }
    }

    fn references_beyond_the_declared_field(
        self,
        read: &Type,
        (owner, label): (&TypedExpr, &FieldLabel),
    ) -> usize {
        (self.lent_places().declared_field(&owner.ty, &label.name)).map_or(0, |declared| {
            (read.reference_depth()).saturating_sub(declared.reference_depth())
        })
    }

    fn lent_places(self) -> LentPlaces<'p> {
        LentPlaces::new(self.rules.program())
    }
}
