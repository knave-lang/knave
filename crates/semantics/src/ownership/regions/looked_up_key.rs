use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct LookedUpKey<'e> {
    key: &'e TypedExpr,
}

impl<'e> LookedUpKey<'e> {
    pub(super) fn new(key: &'e TypedExpr) -> Self {
        Self { key }
    }

    pub(super) fn holds_a_borrow_beneath_its_reference(&self, rules: &dyn RegionRules) -> bool {
        rules.program().type_holds_borrow(self.key.ty.referent())
    }

    pub(super) fn reference_read_through(&self) -> Option<BindingId> {
        let place = Self::dereferenced(self.read_place()?).field_place()?;
        place.root_type.is_reference().then_some(place.root)
    }

    fn read_place(&self) -> Option<&'e TypedExpr> {
        match &self.key.kind {
            TypedExprKind::Borrow(_, place) if Self::is_a_local(place) => None,
            TypedExprKind::Borrow(_, place) => Some(place),
            _ => Some(self.key),
        }
    }

    fn is_a_local(place: &TypedExpr) -> bool {
        matches!(place.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
    }

    fn dereferenced(read: &TypedExpr) -> &TypedExpr {
        match &read.kind {
            TypedExprKind::Deref(reference) => reference,
            _ => read,
        }
    }
}
