use std::rc::Rc;

use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{FieldPlace, Type, TypeDeclarations};

#[derive(Clone, Copy)]
pub struct PartTypes<'a> {
    types: &'a TypeDeclarations,
}

impl<'a> PartTypes<'a> {
    pub fn new(types: &'a TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn at(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        match (label.spelling, owner) {
            (FieldSpelling::Pair(position), Type::Named(_, parts)) => {
                position.part_of(parts).cloned()
            }
            (_, Type::Named(binding, arguments)) => {
                (self.types.structs().get(*binding)?).instantiated_field(&label.name, arguments)
            }
            _ => None,
        }
    }

    pub fn along(&self, place: &FieldPlace<'_>) -> Vec<Type> {
        let mut parts = vec![place.root_type.clone()];
        for label in &place.path {
            let Some(part) = parts.last().and_then(|owner| self.at(owner, label)) else {
                break;
            };
            parts.push(part);
        }
        parts
    }

    pub fn declared_at<'t>(&self, owner: &'t Type, label: &FieldLabel) -> Option<&'t Type>
    where
        'a: 't,
    {
        let Type::Named(binding, arguments) = owner else {
            return None;
        };
        if let FieldSpelling::Pair(position) = label.spelling {
            return position.part_of(arguments);
        }
        let definition = self.types.structs().get(*binding)?;
        match definition.field(&label.name)? {
            Type::Generic(generic) => {
                let position = (definition.params.iter()).position(|param| param.id == *generic)?;
                arguments.get(position)
            }
            declared => Some(declared),
        }
    }

    pub fn named(&self, owner: &Type, name: &str) -> Option<Type> {
        (self.in_every_value(owner)?.into_iter())
            .find_map(|(held, part_type)| (*held == *name).then_some(part_type))
    }

    pub fn in_every_value(&self, owner: &Type) -> Option<Vec<(Rc<str>, Type)>> {
        let Type::Named(binding, arguments) = owner else {
            return None;
        };
        match self.types.structs().get(*binding) {
            Some(definition) => Some(definition.instantiated_fields(arguments)),
            None => self.in_the_only_variant(*binding, arguments),
        }
    }

    fn in_the_only_variant(
        &self,
        owner: BindingId,
        arguments: &[Type],
    ) -> Option<Vec<(Rc<str>, Type)>> {
        let definition = self.types.enums().get(owner)?;
        if definition.variants.len() != 1 {
            return None;
        }
        let payload = definition.instantiated_payload(0, arguments)?;
        let positions = (0..).map(|position: usize| Rc::from(position.to_string()));
        Some(positions.zip(payload).collect())
    }
}
