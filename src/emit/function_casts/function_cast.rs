use crate::emit::type_position::TypePosition;
use crate::types::{Type, TypedExpr};

pub(in crate::emit) struct FunctionCast {
    pub(in crate::emit) ty: Type,
    pub(in crate::emit) position: TypePosition,
}

impl FunctionCast {
    pub(super) fn to(ty: Type) -> Self {
        Self {
            ty,
            position: TypePosition::Value,
        }
    }

    pub(super) fn in_a_shared_field(function: &TypedExpr) -> Self {
        Self {
            ty: function.ty.clone(),
            position: TypePosition::SharedField,
        }
    }
}
