use rustc_hash::{FxHashMap, FxHashSet};

use super::literal_origin::LiteralOrigin;
use crate::types::ty::GenericId;
use crate::types::unifier::LiteralKind;

#[derive(Default)]
pub struct GenericOrigins {
    literals: FxHashMap<GenericId, LiteralOrigin>,
    from_disputed_literals: FxHashSet<GenericId>,
    inferred: FxHashSet<GenericId>,
}

impl GenericOrigins {
    pub(in crate::types) fn mark_literal(&mut self, generic: GenericId, literal: LiteralOrigin) {
        self.literals.insert(generic, literal);
    }

    pub(super) fn with_disputed_as_type_parameters(mut self) -> Self {
        let disputed = (self.literals).extract_if(|_, literal| !literal.is_open());
        self.from_disputed_literals = disputed.map(|(generic, _)| generic).collect();
        self
    }

    pub(in crate::types) fn mark_inferred(&mut self, generic: GenericId) {
        self.inferred.insert(generic);
    }

    pub fn literal(&self, generic: GenericId) -> Option<LiteralKind> {
        (self.literals.get(&generic)).map(|literal| literal.kind())
    }

    pub fn is_from_a_disputed_literal(&self, generic: GenericId) -> bool {
        self.from_disputed_literals.contains(&generic)
    }

    pub fn has_literals(&self) -> bool {
        !self.literals.is_empty()
    }

    pub fn is_inferred(&self, generic: GenericId) -> bool {
        self.inferred.contains(&generic)
    }
}

#[cfg(test)]
mod tests {
    use super::{GenericOrigins, LiteralOrigin};
    use crate::types::ty::GenericId;
    use crate::types::unifier::LiteralKind;

    struct Generics;

    impl Generics {
        fn marked() -> GenericId {
            GenericId::new(0)
        }

        fn unmarked() -> GenericId {
            GenericId::new(1)
        }
    }

    #[test]
    fn a_generic_marked_as_a_literal_reads_back_its_literal() {
        let mut origins = GenericOrigins::default();
        origins.mark_literal(Generics::marked(), LiteralOrigin::Open(LiteralKind::Float));
        assert_eq!(
            origins.literal(Generics::marked()),
            Some(LiteralKind::Float)
        );
        assert_eq!(origins.literal(Generics::unmarked()), None);
    }

    #[test]
    fn only_a_marked_literal_makes_the_origins_hold_literals() {
        let mut origins = GenericOrigins::default();
        assert!(!origins.has_literals());
        origins.mark_literal(Generics::marked(), LiteralOrigin::Open(LiteralKind::Float));
        assert!(origins.has_literals());
    }

    #[test]
    fn only_a_disputed_literal_becomes_a_type_parameter() {
        let mut origins = GenericOrigins::default();
        origins.mark_literal(Generics::marked(), LiteralOrigin::Open(LiteralKind::Float));
        origins.mark_literal(
            Generics::unmarked(),
            LiteralOrigin::Disputed(LiteralKind::Integer),
        );
        assert!(origins.literal(Generics::unmarked()).is_some());
        let settled = origins.with_disputed_as_type_parameters();
        assert!(settled.literal(Generics::marked()).is_some());
        assert!(settled.literal(Generics::unmarked()).is_none());
        assert!(!settled.is_from_a_disputed_literal(Generics::marked()));
        assert!(settled.is_from_a_disputed_literal(Generics::unmarked()));
    }

    #[test]
    fn only_a_generic_marked_as_inferred_is_inferred() {
        let mut origins = GenericOrigins::default();
        origins.mark_inferred(Generics::marked());
        assert!(origins.is_inferred(Generics::marked()));
        assert!(!origins.is_inferred(Generics::unmarked()));
    }
}
