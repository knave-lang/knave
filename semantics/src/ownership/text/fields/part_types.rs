use crate::core::BindingId;
use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::ownership::text::text_types::TextTypes;
use crate::types::Type;

pub struct PartTypes<'t, 'p> {
    types: TextTypes<'p>,
    matched: &'t Type,
}

impl<'t, 'p> PartTypes<'t, 'p> {
    pub fn new(types: TextTypes<'p>, matched: &'t Type) -> Self {
        Self { types, matched }
    }

    pub fn payload(&self, variant: BindingId, field: usize) -> Type {
        let payloads = self.types.payloads();
        match payloads.field(variant, field) {
            Some((_, declared)) => self.given(&payloads.arguments(variant, field), declared),
            None => Type::unit(),
        }
    }

    pub fn fields(&self, structure: BindingId) -> Vec<Type> {
        let structure = Type::Named(structure, Vec::new());
        let definition = self.types.fields().structure_of(&structure);
        (definition.iter())
            .flat_map(|(_, definition)| {
                (definition.fields.iter()).map(|(_, declared)| {
                    self.given(&FieldArguments::of(&definition.params, declared), declared)
                })
            })
            .collect()
    }

    fn given(&self, arguments: &FieldArguments, declared: &Type) -> Type {
        match arguments.whole() {
            Some(argument) => Self::argument_of(self.matched, argument).unwrap_or_else(Type::unit),
            None => declared.clone(),
        }
    }

    fn argument_of(ty: &Type, argument: usize) -> Option<Type> {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::argument_of(inner, argument),
            Type::Named(_, arguments) => arguments.get(argument).cloned(),
            _ => None,
        }
    }
}
