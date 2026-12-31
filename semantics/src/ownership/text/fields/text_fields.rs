use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::types::{FieldTraitPlan, FieldTraits, StructDefinition, Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct TextFields<'p> {
    program: &'p TypedProgram,
}

impl<'p> TextFields<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn structure_of(&self, ty: &Type) -> Option<(BindingId, &'p StructDefinition)> {
        self.program
            .declarations
            .types()
            .structs()
            .behind(ty)
            .map(|found| (found.binding, found.definition))
    }

    pub fn field_of(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        if let (FieldSpelling::Pair(part), Type::Named(_, parts)) =
            (&label.spelling, owner.innermost_referent())
        {
            return part.part_of(parts).cloned();
        }
        let structs = self.program.declarations.types().structs();
        structs.behind(owner).and_then(|found| {
            found
                .definition
                .instantiated_field(&label.name, found.arguments)
        })
    }

    pub fn arguments(&self, structure: BindingId, name: &str) -> FieldArguments {
        self.structure_of(&Type::Named(structure, Vec::new()))
            .and_then(|(_, definition)| {
                let (_, ty) = (definition.fields.iter()).find(|(field, _)| **field == *name)?;
                Some(FieldArguments::of(&definition.params, ty))
            })
            .unwrap_or_default()
    }

    pub fn traits(&self) -> &'p FieldTraits {
        self.program
            .declarations
            .traits()
            .rust_paths()
            .field_traits()
    }

    pub fn trait_owner(&self, label: &str) -> Option<BindingId> {
        (self.traits().plans_reading(label)).find_map(FieldTraitPlan::first_owner)
    }
}
