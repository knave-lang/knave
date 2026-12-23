use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{StructTable, Type};

pub struct StoredParts<'r> {
    structs: &'r StructTable,
}

impl<'r> StoredParts<'r> {
    pub fn new(structs: &'r StructTable) -> Self {
        Self { structs }
    }

    pub fn are_references_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.stored_part(owner, label)
            .is_some_and(|part| part.is_reference())
    }

    pub fn are_shared_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        matches!(self.stored_part(owner, label), Some(Type::Ref(..)))
    }

    pub fn struct_behind(&self, owner: &Type) -> Option<BindingId> {
        self.structs.behind(owner).map(|found| found.binding)
    }

    pub fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }

    fn stored_part<'t>(&'t self, owner: &'t Type, label: &FieldLabel) -> Option<&'t Type> {
        match (label.spelling, Self::behind_references(owner)) {
            (FieldSpelling::Pair(position), Type::Named(_, parts)) => position.part_of(parts),
            _ => self.stored_field(owner, &label.name),
        }
    }

    fn stored_field<'t>(&'t self, owner: &'t Type, field: &str) -> Option<&'t Type> {
        let found = self.structs.behind(owner)?;
        match found.definition.field(field)? {
            Type::Generic(generic) => {
                let position = (found.definition.params.iter())
                    .position(|parameter| parameter.id == *generic)?;
                found.arguments.get(position)
            }
            declared => Some(declared),
        }
    }
}
