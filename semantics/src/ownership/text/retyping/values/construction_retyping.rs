use crate::core::{BindingId, FieldLabel};
use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::ownership::text::retyping::layers::reference_layers::ReferenceLayers;
use crate::ownership::text::text_types::TextTypes;
use crate::types::{Type, TypedExpr};

pub struct ConstructionRetyping<'p> {
    types: TextTypes<'p>,
    decided: Type,
}

impl<'p> ConstructionRetyping<'p> {
    pub fn new(types: TextTypes<'p>, decided: Type) -> Self {
        Self { types, decided }
    }

    pub fn variant(
        self,
        variant: BindingId,
        payloads: impl Iterator<Item = (usize, Type)>,
    ) -> Type {
        let declared = self.types.payloads();
        let held = payloads
            .map(|(field, held)| (declared.arguments(variant, field), held))
            .collect();
        self.holding(held)
    }

    pub fn structure(self, structure: BindingId, fields: &[(FieldLabel, TypedExpr)]) -> Type {
        let declared = Type::Named(structure, Vec::new());
        let Some((_, definition)) = self.types.fields().structure_of(&declared) else {
            return self.decided;
        };
        let held = (fields.iter())
            .filter_map(|(label, value)| {
                let (_, ty) = (definition.fields.iter()).find(|(name, _)| **name == *label.name)?;
                Some((FieldArguments::of(&definition.params, ty), value.ty.clone()))
            })
            .collect();
        self.holding(held)
    }

    fn holding(self, held: Vec<(FieldArguments, Type)>) -> Type {
        let mut position = 0;
        self.decided.map_parts(|argument| {
            let given = (held.iter()).find(|(arguments, _)| arguments.whole() == Some(position));
            position += 1;
            match given {
                Some((_, held)) => ReferenceLayers::restored(argument, held),
                None => argument.clone(),
            }
        })
    }
}
