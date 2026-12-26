use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::types::declarations::DeclaredGenerics;
use crate::types::ty::{GenericId, GenericParam};
use crate::types::unifier::LiteralKind;

#[derive(Default)]
pub(in crate::types) struct GenericOrigins {
    associated_types: FxHashMap<GenericId, Rc<str>>,
    literals: FxHashMap<GenericId, LiteralKind>,
    inferred: FxHashSet<GenericId>,
}

impl GenericOrigins {
    pub(in crate::types) fn name_associated_type(&mut self, generic: GenericId, name: Rc<str>) {
        self.associated_types.insert(generic, name);
    }

    pub(in crate::types) fn mark_literal(&mut self, generic: GenericId, literal: LiteralKind) {
        self.literals.insert(generic, literal);
    }

    pub(in crate::types) fn mark_inferred(&mut self, generic: GenericId) {
        self.inferred.insert(generic);
    }

    pub(in crate::types) fn literal(&self, generic: GenericId) -> Option<LiteralKind> {
        self.literals.get(&generic).copied()
    }

    pub(in crate::types) fn is_inferred(&self, generic: GenericId) -> bool {
        self.inferred.contains(&generic)
    }

    pub(in crate::types) fn declaring(
        self,
        params: FxHashMap<GenericId, GenericParam>,
    ) -> DeclaredGenerics {
        DeclaredGenerics {
            params,
            associated_types: self.associated_types,
            literals: self.literals,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::GenericOrigins;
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
        origins.mark_literal(Generics::marked(), LiteralKind::Float);
        assert_eq!(
            origins.literal(Generics::marked()),
            Some(LiteralKind::Float)
        );
        assert_eq!(origins.literal(Generics::unmarked()), None);
    }

    #[test]
    fn only_a_generic_marked_as_inferred_is_inferred() {
        let mut origins = GenericOrigins::default();
        origins.mark_inferred(Generics::marked());
        assert!(origins.is_inferred(Generics::marked()));
        assert!(!origins.is_inferred(Generics::unmarked()));
    }

    #[test]
    fn the_declared_generics_name_each_associated_type() {
        let mut origins = GenericOrigins::default();
        origins.name_associated_type(Generics::marked(), "item".into());
        let declared = origins.declaring(FxHashMap::default());
        let name = declared.associated_types.get(&Generics::marked());
        assert_eq!(name.map(|name| &**name), Some("item"));
        assert!(
            !declared
                .associated_types
                .contains_key(&Generics::unmarked())
        );
    }
}
