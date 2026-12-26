use crate::types::{ClosureKind, Type};

pub(super) struct SlotSignature {
    pub(super) parameters: Vec<Type>,
    pub(super) result: Type,
}

impl SlotSignature {
    pub(super) fn into_type(self) -> Type {
        Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result))
    }
}
