use crate::core::PrimitiveType;
use crate::types::{Collection, RustTypeTable, Type};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Stated,
    Coerced,
    Opaque,
    Passed,
    Open,
}

impl Place {
    pub(super) fn of_declared(ty: &Type) -> Self {
        if ty.is_concrete() {
            Self::Stated
        } else {
            Self::Open
        }
    }

    pub(super) fn beside_other_arguments(self) -> Self {
        match self {
            Self::Open => Self::Passed,
            _ => self,
        }
    }

    pub(super) fn behind_a_borrow_of(self, value: &Type, rust_types: &RustTypeTable) -> Self {
        let is_coerced = *value == Type::Primitive(PrimitiveType::String)
            || Collection::of(value, rust_types).is_some();
        match self {
            Self::Stated if is_coerced => Self::Coerced,
            _ => self,
        }
    }
}
