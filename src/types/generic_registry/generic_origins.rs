use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::types::ty::GenericId;
use crate::types::unifier::LiteralKind;

#[derive(Default)]
pub struct GenericOrigins {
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

    pub fn literals(&self) -> &FxHashMap<GenericId, LiteralKind> {
        &self.literals
    }

    pub fn is_inferred(&self, generic: GenericId) -> bool {
        self.inferred.contains(&generic)
    }

    pub fn is_associated_type(&self, generic: GenericId) -> bool {
        self.associated_types.contains_key(&generic)
    }

    pub fn associated_type(&self, generic: GenericId) -> Option<&Rc<str>> {
        self.associated_types.get(&generic)
    }
}

#[cfg(test)]
mod tests {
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
            origins.literals().get(&Generics::marked()),
            Some(&LiteralKind::Float)
        );
        assert_eq!(origins.literals().get(&Generics::unmarked()), None);
    }

    #[test]
    fn only_a_generic_marked_as_inferred_is_inferred() {
        let mut origins = GenericOrigins::default();
        origins.mark_inferred(Generics::marked());
        assert!(origins.is_inferred(Generics::marked()));
        assert!(!origins.is_inferred(Generics::unmarked()));
    }

    #[test]
    fn a_generic_named_as_an_associated_type_reads_back_its_name() {
        let mut origins = GenericOrigins::default();
        origins.name_associated_type(Generics::marked(), "item".into());
        let name = origins.associated_type(Generics::marked());
        assert_eq!(name.map(|name| &**name), Some("item"));
        assert!(origins.is_associated_type(Generics::marked()));
        assert!(!origins.is_associated_type(Generics::unmarked()));
    }
}
