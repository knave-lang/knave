use rustc_hash::FxHashSet;

use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct PassedLiteral {
    receiver: GenericId,
    passed: Option<Type>,
}

impl PassedLiteral {
    pub(in crate::types) fn new(receiver: GenericId, passed: Option<Type>) -> Self {
        Self { receiver, passed }
    }

    pub(in crate::types) fn receiver(&self) -> GenericId {
        self.receiver
    }

    pub(in crate::types) fn passed_generic(&self) -> Option<GenericId> {
        match self.passed {
            Some(Type::Generic(generic)) => Some(generic),
            _ => None,
        }
    }

    pub(in crate::types) fn passes(&self, ty: &Type) -> bool {
        self.passed.as_ref() == Some(ty)
    }

    pub(in crate::types) fn passes_one_of(&self, generics: &FxHashSet<GenericId>) -> bool {
        (self.passed_generic()).is_some_and(|generic| generics.contains(&generic))
    }
}
