use rustc_hash::{FxHashMap, FxHashSet};

use crate::types::literal_kind::LiteralKind;
use crate::types::ty::GenericId;

#[derive(Default)]
pub struct GenericOrigins {
    literals: FxHashMap<GenericId, LiteralKind>,
    inferred: FxHashSet<GenericId>,
}

impl GenericOrigins {
    pub(in crate::types) fn mark_literal(&mut self, generic: GenericId, literal: LiteralKind) {
        self.literals.insert(generic, literal);
    }

    pub(in crate::types) fn mark_inferred(&mut self, generic: GenericId) {
        self.inferred.insert(generic);
    }

    pub fn literal(&self, generic: GenericId) -> Option<LiteralKind> {
        self.literals.get(&generic).copied()
    }

    pub fn is_literal(&self, generic: GenericId) -> bool {
        self.literals.contains_key(&generic)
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
    use super::GenericOrigins;
    use crate::types::literal_kind::LiteralKind;
    use crate::types::ty::GenericId;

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
        origins.mark_literal(Generics::marked(), LiteralKind::Float);
        assert_eq!(
            origins.literal(Generics::marked()),
            Some(LiteralKind::Float)
        );
        assert_eq!(origins.literal(Generics::unmarked()), None);
    }

    #[test]
    fn only_a_generic_marked_as_a_literal_is_a_literal() {
        let mut origins = GenericOrigins::default();
        assert!(!origins.has_literals());
        origins.mark_literal(Generics::marked(), LiteralKind::Float);
        assert!(origins.has_literals());
        assert!(origins.is_literal(Generics::marked()));
        assert!(!origins.is_literal(Generics::unmarked()));
    }

    #[test]
    fn only_a_generic_marked_as_inferred_is_inferred() {
        let mut origins = GenericOrigins::default();
        origins.mark_inferred(Generics::marked());
        assert!(origins.is_inferred(Generics::marked()));
        assert!(!origins.is_inferred(Generics::unmarked()));
    }
}
