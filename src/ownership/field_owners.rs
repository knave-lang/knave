use rustc_hash::FxHashSet;

use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{StructTable, Type, TypedExpr};

pub struct FieldOwners<'a> {
    structs: &'a StructTable,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct OwnedField<'t> {
    pub label: &'t FieldLabel,
    pub owner: BindingId,
}

impl<'a> FieldOwners<'a> {
    pub fn new(structs: &'a StructTable, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self { structs, destroyed }
    }

    pub fn destroyed_owner_of<'t>(&self, read: &'t TypedExpr) -> Option<OwnedField<'t>> {
        let place = read.field_place()?;
        let mut holder = place.root_type.clone();
        let mut owned = None;
        for label in place.path {
            let Type::Named(owner, arguments) = &holder else {
                return None;
            };
            if self.destroyed.contains(owner) {
                owned = Some(OwnedField {
                    label,
                    owner: *owner,
                });
            }
            holder = self.field_type(*owner, arguments, label)?;
        }
        owned
    }

    fn field_type(&self, owner: BindingId, arguments: &[Type], label: &FieldLabel) -> Option<Type> {
        if let FieldSpelling::Pair(position) = label.spelling {
            return position.part_of(arguments).cloned();
        }
        (self.structs.get(owner)?.instantiated_fields(arguments))
            .into_iter()
            .find_map(|(name, field_type)| (name == label.name).then_some(field_type))
    }
}
