use crate::core::PrimitiveType;
use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct OperandTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> OperandTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn is_builtin(&self, ty: &Type) -> bool {
        self.primitive(ty).is_some_and(|primitive| {
            primitive.is_integer()
                || primitive.is_float()
                || matches!(primitive, PrimitiveType::Bool | PrimitiveType::Char)
        })
    }

    pub fn is_integer(&self, ty: &Type) -> bool {
        self.primitive(ty)
            .is_some_and(|primitive| primitive.is_integer())
    }

    pub fn is_float(&self, ty: &Type) -> bool {
        self.primitive(ty)
            .is_some_and(|primitive| primitive.is_float())
    }

    pub fn primitive(&self, ty: &Type) -> Option<PrimitiveType> {
        match ty {
            Type::Primitive(primitive) => Some(*primitive),
            Type::Generic(generic) => self
                .program
                .literal_generics
                .get(generic)
                .map(|literal| literal.default_type()),
            _ => None,
        }
    }
}
