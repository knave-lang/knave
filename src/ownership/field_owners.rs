use rustc_hash::FxHashSet;

use super::part_types::PartTypes;
use crate::core::{BindingId, FieldLabel};
use crate::types::{Type, TypeDeclarations, TypedExpr};

pub struct FieldOwners<'a> {
    parts: PartTypes<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct OwnedField<'t> {
    pub label: &'t FieldLabel,
    pub owner: BindingId,
}

impl<'a> FieldOwners<'a> {
    pub fn new(types: &'a TypeDeclarations, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self {
            parts: PartTypes::new(types),
            destroyed,
        }
    }

    pub fn destroyed_owner_of<'t>(&self, read: &'t TypedExpr) -> Option<OwnedField<'t>> {
        let place = read.field_place()?;
        let mut holder = place.root_type.clone();
        let mut owned = None;
        for label in place.path {
            let Type::Named(owner, _) = &holder else {
                return None;
            };
            if self.destroyed.contains(owner) {
                owned = Some(OwnedField {
                    label,
                    owner: *owner,
                });
            }
            holder = self.parts.at(&holder, label)?;
        }
        owned
    }
}
