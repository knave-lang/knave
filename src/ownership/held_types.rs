use std::rc::Rc;

use crate::core::{FieldLabel, FieldSpelling};
use crate::types::{StructTable, Type};

#[derive(Clone, Copy)]
pub struct HeldTypes<'a> {
    structs: &'a StructTable,
}

impl<'a> HeldTypes<'a> {
    pub fn new(structs: &'a StructTable) -> Self {
        Self { structs }
    }

    pub fn at(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        match (label.spelling, owner) {
            (FieldSpelling::Pair(position), Type::Named(_, parts)) => {
                position.part_of(parts).cloned()
            }
            _ => self.named(owner, &label.name),
        }
    }

    pub fn all(&self, owner: &Type) -> Vec<(Rc<str>, Type)> {
        let Type::Named(binding, _) = owner else {
            return Vec::new();
        };
        let fields = self
            .structs
            .get(*binding)
            .map(|definition| &definition.fields);
        fields
            .into_iter()
            .flatten()
            .filter_map(|(name, _)| Some((name.clone(), self.named(owner, name)?)))
            .collect()
    }

    fn named(&self, owner: &Type, field: &str) -> Option<Type> {
        let Type::Named(binding, arguments) = owner else {
            return None;
        };
        let definition = self.structs.get(*binding)?;
        let field_type = definition.instantiated_field(field, arguments)?;
        Some(if definition.holds_reference_in(field, arguments) {
            Type::shared(field_type)
        } else {
            field_type
        })
    }
}
