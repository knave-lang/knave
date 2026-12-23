use rustc_hash::{FxHashMap, FxHashSet};

use super::ty::{GenericId, Type, TypeVar};
use super::unifier::{LiteralKind, Unifier};

#[derive(Default)]
pub struct SchemeLiterals {
    kinds: FxHashMap<GenericId, LiteralKind>,
    instances: Vec<(GenericId, TypeVar)>,
    left_open: FxHashSet<GenericId>,
}

impl SchemeLiterals {
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    pub fn kind_of(&self, generic: GenericId) -> Option<LiteralKind> {
        self.kinds.get(&generic).copied()
    }

    pub(super) fn contains(&self, generic: GenericId) -> bool {
        self.kinds.contains_key(&generic)
    }

    pub(super) fn mark(&mut self, generic: GenericId, kind: LiteralKind) {
        self.kinds.insert(generic, kind);
    }

    pub(super) fn instantiate(&mut self, generic: GenericId, unifier: &mut Unifier) -> Type {
        let Some(kind) = self.kind_of(generic) else {
            return unifier.fresh();
        };
        let instance = unifier.fresh_literal(kind);
        if let Type::Var(var) = instance {
            self.instances.push((generic, var));
        }
        instance
    }

    pub(super) fn note_left_open(&mut self, unifier: &Unifier) {
        let open = (self.instances.drain(..))
            .filter(|(_, var)| matches!(unifier.shallow(&Type::Var(*var)), Type::Var(_)))
            .map(|(generic, _)| generic);
        self.left_open.extend(open);
    }

    pub(super) fn is_left_open(&self, generic: GenericId) -> bool {
        self.left_open.contains(&generic)
    }
}

#[cfg(test)]
mod tests {
    use super::SchemeLiterals;
    use crate::core::PrimitiveType;
    use crate::source::{SourceId, Span};
    use crate::types::unifier::{LiteralKind, Unifier};
    use crate::types::{GenericId, Type};

    struct SchemeLiteralsFixture {
        literals: SchemeLiterals,
        unifier: Unifier,
    }

    impl SchemeLiteralsFixture {
        fn literal() -> GenericId {
            GenericId::new(0)
        }

        fn new() -> Self {
            let mut literals = SchemeLiterals::default();
            literals.mark(Self::literal(), LiteralKind::Integer);
            Self {
                literals,
                unifier: Unifier::default(),
            }
        }

        fn use_literal(&mut self) -> Type {
            (self.literals).instantiate(Self::literal(), &mut self.unifier)
        }

        fn use_literal_as(&mut self, ty: &Type) {
            let instance = self.use_literal();
            let span = Span::new(SourceId::new(0), 0..1);
            let unified = self.unifier.unify(ty, &instance, span);
            assert!(unified.is_ok());
        }

        fn leaves_literal_open(mut self) -> bool {
            self.literals.note_left_open(&self.unifier);
            self.literals.is_left_open(Self::literal())
        }
    }

    #[test]
    fn a_use_that_no_type_decides_leaves_the_literal_open() {
        let mut fixture = SchemeLiteralsFixture::new();
        fixture.use_literal_as(&Type::Primitive(PrimitiveType::U8));
        fixture.use_literal();
        assert!(fixture.leaves_literal_open());
    }

    #[test]
    fn a_use_that_takes_the_default_type_decides_the_literal() {
        let mut fixture = SchemeLiteralsFixture::new();
        fixture.use_literal_as(&Type::Primitive(PrimitiveType::I64));
        assert!(!fixture.leaves_literal_open());
    }
}
