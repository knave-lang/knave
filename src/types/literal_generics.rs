use super::ty::{GenericId, Type};
use crate::core::PrimitiveType;

pub(super) struct LiteralGenerics {
    defaults: Vec<(GenericId, PrimitiveType)>,
}

impl LiteralGenerics {
    pub(super) fn new(defaults: Vec<(GenericId, PrimitiveType)>) -> Self {
        Self { defaults }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.defaults.is_empty()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = GenericId> {
        self.defaults.iter().map(|(generic, _)| *generic)
    }

    pub(super) fn contains(&self, generic: GenericId) -> bool {
        self.iter().any(|literal| literal == generic)
    }

    pub(super) fn defaults_to(&self, generic: GenericId, ty: &Type) -> bool {
        (self.defaults.iter())
            .any(|(literal, default)| *literal == generic && *ty == Type::Primitive(*default))
    }
}
