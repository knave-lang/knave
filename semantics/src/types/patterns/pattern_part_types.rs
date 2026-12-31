use crate::core::BindingId;
use crate::types::declared_types::EnumCases;
use crate::types::ty::Type;
use crate::types::typed::{TypedPattern, TypedPatternKind, TypedProgram};

pub struct PatternPartTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> PatternPartTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of(&self, pattern: &TypedPattern, arguments: &[Type]) -> Vec<Type> {
        match &pattern.kind {
            TypedPatternKind::Variant(variant, parts) => {
                let types = self.program.declarations.types();
                let cases = EnumCases::new(types, &self.program.bindings);
                let stored = cases.payload_of(*variant, arguments);
                (parts.iter().zip(stored))
                    .map(|(part, stored)| Self::unboxed(part, stored))
                    .collect()
            }
            TypedPatternKind::Struct(structure, _) => self.field_types(*structure, arguments),
            _ => Vec::new(),
        }
    }

    fn unboxed(part: &TypedPattern, stored: Type) -> Type {
        match stored {
            Type::Named(_, mut arguments) if part.boxed => arguments.remove(0),
            stored => stored,
        }
    }

    fn field_types(&self, structure: BindingId, arguments: &[Type]) -> Vec<Type> {
        let structs = self.program.declarations.types().structs();
        (structs.get(structure).into_iter())
            .flat_map(|definition| definition.instantiated_fields(arguments))
            .map(|(_, field_type)| field_type)
            .collect()
    }
}
