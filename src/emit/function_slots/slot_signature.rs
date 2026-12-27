use crate::types::{ClosureKind, Type};

pub(super) struct SlotSignature {
    parameters: Vec<Type>,
    result: Type,
}

impl SlotSignature {
    pub(super) fn new(parameters: Vec<Type>, result: Type) -> Self {
        Self { parameters, result }
    }

    pub(super) fn parts_of(function: &Type) -> Option<(&[Type], &Type)> {
        match function {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::parts_of(inner),
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }

    pub(super) fn parameters(&self) -> &[Type] {
        &self.parameters
    }

    pub(super) fn result(&self) -> &Type {
        &self.result
    }

    pub(super) fn into_type(self) -> Type {
        Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result))
    }
}
