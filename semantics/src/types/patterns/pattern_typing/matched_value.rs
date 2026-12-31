use crate::core::ReferenceKind;
use crate::types::peeling::ReferencePeeling;
use crate::types::ty::Type;
use crate::types::unifier::Unifier;

pub(super) struct MatchedValue<'e> {
    expected: &'e Type,
    matched: Type,
    own_mode: Option<ReferenceKind>,
    inherited: Option<ReferenceKind>,
}

impl<'e> MatchedValue<'e> {
    pub(super) fn new(
        expected: &'e Type,
        inherited: Option<ReferenceKind>,
        unifier: &Unifier,
    ) -> Self {
        let (matched, own_mode) = ReferencePeeling::new(unifier).peel(expected);
        Self {
            expected,
            matched,
            own_mode,
            inherited,
        }
    }

    pub(super) fn expected(&self) -> &'e Type {
        self.expected
    }

    pub(super) fn matched(&self) -> &Type {
        &self.matched
    }

    pub(super) fn into_matched(self) -> Type {
        self.matched
    }

    pub(super) fn mode(&self) -> Option<ReferenceKind> {
        self.own_mode.or(self.inherited)
    }

    pub(super) fn binder_type(self, resolved_position: Type) -> Type {
        Self::binding_mode_type(resolved_position, self.inherited)
    }

    fn binding_mode_type(matched: Type, mode: Option<ReferenceKind>) -> Type {
        match mode {
            Some(ReferenceKind::Shared) => Type::shared(matched),
            Some(ReferenceKind::Mutable) => Type::mutable(matched),
            None => matched,
        }
    }
}
