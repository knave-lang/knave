use crate::types::{Type, TypeVar};

pub(super) struct UnnamedType;

impl UnnamedType {
    pub(super) fn placeholder() -> Type {
        Type::Var(TypeVar::new(0))
    }

    pub(super) fn is_placeholder(ty: &Type) -> bool {
        *ty == Self::placeholder()
    }

    pub(super) fn in_place_of_functions(ty: &Type) -> Type {
        match ty {
            Type::Function(..) => Self::placeholder(),
            _ => ty.map_parts(Self::in_place_of_functions),
        }
    }
}
