use crate::types::{ClosureKind, Type};

pub(super) struct SlotSignature {
    pub(super) parameters: Vec<Type>,
    pub(super) result: Type,
}

impl SlotSignature {
    pub(super) fn parts_of(function: &Type) -> Option<(&[Type], &Type)> {
        match function {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::parts_of(inner),
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }

    pub(super) fn into_type(self) -> Type {
        Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result))
    }
}
