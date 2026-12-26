use crate::types::{Type, TypeVar};

pub(super) struct UnnamedType;

impl UnnamedType {
    pub(super) fn placeholder() -> Type {
        Type::Var(TypeVar::new(0))
    }
}
