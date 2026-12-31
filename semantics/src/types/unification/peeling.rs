use super::unifier::Unifier;
use crate::core::ReferenceKind;
use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub(in crate::types) struct ReferencePeeling<'a> {
    unifier: &'a Unifier,
}

impl<'a> ReferencePeeling<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier) -> Self {
        Self { unifier }
    }

    pub(in crate::types) fn peel(&self, ty: &Type) -> (Type, Option<ReferenceKind>) {
        let mut matched = self.unifier.resolve(ty);
        let mut mode = None;
        loop {
            match matched.clone() {
                Type::Ref(_, inner) => {
                    mode.get_or_insert(ReferenceKind::Shared);
                    matched = self.unifier.resolve(&inner);
                }
                Type::Mut(_, inner) => {
                    mode.get_or_insert(ReferenceKind::Mutable);
                    matched = self.unifier.resolve(&inner);
                }
                _ => return (matched, mode),
            }
        }
    }

    pub(in crate::types) fn has_shared_layer(&self, ty: &Type) -> bool {
        let mut matched = self.unifier.resolve(ty);
        loop {
            match matched {
                Type::Ref(..) => return true,
                Type::Mut(_, inner) => matched = self.unifier.resolve(&inner),
                _ => return false,
            }
        }
    }
}
