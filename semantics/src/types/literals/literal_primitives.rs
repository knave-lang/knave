use crate::core::PrimitiveType;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

#[derive(Clone, Copy)]
pub struct LiteralPrimitives<'p> {
    program: &'p TypedProgram,
}

impl<'p> LiteralPrimitives<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn primitive(&self, ty: &Type) -> Option<PrimitiveType> {
        match ty {
            Type::Primitive(primitive) => Some(*primitive),
            Type::Generic(generic) => self.literal_primitive(*generic),
            _ => None,
        }
    }

    fn literal_primitive(&self, generic: GenericId) -> Option<PrimitiveType> {
        let literal = self.program.generic_origins.literal(generic)?;
        let instantiations = &self.program.ownership.single_instantiations;
        match instantiations.type_of(generic) {
            Some(Type::Primitive(pinned)) => Some(*pinned),
            _ => literal.default_primitive(),
        }
    }
}
