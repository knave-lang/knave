use rustc_hash::FxHashSet;

use super::ty::{GenericId, Type};

pub(super) struct PassedLiteral {
    receiver: GenericId,
    passed: Option<Type>,
}

impl PassedLiteral {
    pub(super) fn new(receiver: GenericId, passed: Option<Type>) -> Self {
        Self { receiver, passed }
    }

    pub(super) fn receiver(&self) -> GenericId {
        self.receiver
    }

    pub(super) fn passed_generic(&self) -> Option<GenericId> {
        match self.passed {
            Some(Type::Generic(generic)) => Some(generic),
            _ => None,
        }
    }

    pub(super) fn passes(&self, ty: &Type) -> bool {
        self.passed.as_ref() == Some(ty)
    }

    pub(super) fn passes_one_of(&self, generics: &FxHashSet<GenericId>) -> bool {
        (self.passed_generic()).is_some_and(|generic| generics.contains(&generic))
    }
}
