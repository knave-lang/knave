use super::ty::Type;
use super::unifier::Unifier;
use crate::core::ReferenceKind;

#[derive(Clone, Copy)]
pub(super) struct ReferencePeeling<'a> {
    unifier: &'a Unifier,
}

impl<'a> ReferencePeeling<'a> {
    pub(super) fn new(unifier: &'a Unifier) -> Self {
        Self { unifier }
    }

    pub(super) fn peel(&self, ty: &Type) -> (Type, Option<ReferenceKind>) {
        let mut matched = self.unifier.substitution().resolve(ty);
        let mut mode = None;
        loop {
            match matched.clone() {
                Type::Ref(_, inner) => {
                    mode.get_or_insert(ReferenceKind::Shared);
                    matched = self.unifier.substitution().resolve(&inner);
                }
                Type::Mut(_, inner) => {
                    mode.get_or_insert(ReferenceKind::Mutable);
                    matched = self.unifier.substitution().resolve(&inner);
                }
                _ => return (matched, mode),
            }
        }
    }

    pub(super) fn has_shared_layer(&self, ty: &Type) -> bool {
        let mut matched = self.unifier.substitution().resolve(ty);
        loop {
            match matched {
                Type::Ref(..) => return true,
                Type::Mut(_, inner) => matched = self.unifier.substitution().resolve(&inner),
                _ => return false,
            }
        }
    }
}
