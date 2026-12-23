use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::literal_kind::LiteralKind;
use super::open_use::OpenUse;
use super::written_number::WrittenNumber;
use crate::types::ty::{GenericId, Type, TypeVar};
use crate::types::unifier::Unifier;

#[derive(Default)]
pub struct SchemeLiterals {
    kinds: FxHashMap<GenericId, LiteralKind>,
    instances: Vec<(GenericId, TypeVar)>,
    numbers: Vec<(TypeVar, WrittenNumber)>,
    open_uses: Vec<OpenUse>,
}

impl SchemeLiterals {
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    pub fn kind_of(&self, generic: GenericId) -> Option<LiteralKind> {
        self.kinds.get(&generic).copied()
    }

    pub(in crate::types) fn mark(&mut self, generic: GenericId, kind: LiteralKind) {
        self.kinds.insert(generic, kind);
    }

    pub(in crate::types) fn instantiate(
        &mut self,
        generic: GenericId,
        unifier: &mut Unifier,
    ) -> Type {
        let Some(kind) = self.kind_of(generic) else {
            return unifier.fresh();
        };
        let instance = unifier.fresh_literal(kind);
        if let Type::Var(var) = instance {
            self.instances.push((generic, var));
        }
        instance
    }

    pub(in crate::types) fn record_number(&mut self, ty: &Type, number: WrittenNumber) {
        if let Type::Var(var) = ty {
            self.numbers.push((*var, number));
        }
    }

    pub(in crate::types) fn settle_open_uses(&mut self, unifier: &Unifier) {
        let instances = std::mem::take(&mut self.instances);
        let numbers = std::mem::take(&mut self.numbers);
        if instances.is_empty() {
            return;
        }
        let mut open_uses = Self::uses_by_open_type(instances, unifier);
        for (var, number) in numbers {
            if let Type::Var(open) = unifier.shallow(&Type::Var(var))
                && let Some(open_use) = open_uses.get_mut(&open)
            {
                open_use.meet_number(number);
            }
        }
        self.open_uses = open_uses.into_values().collect();
    }

    fn uses_by_open_type(
        instances: Vec<(GenericId, TypeVar)>,
        unifier: &Unifier,
    ) -> BTreeMap<TypeVar, OpenUse> {
        let mut open_uses: BTreeMap<TypeVar, OpenUse> = BTreeMap::new();
        for (generic, var) in instances {
            if let Type::Var(open) = unifier.shallow(&Type::Var(var)) {
                open_uses.entry(open).or_default().receive(generic);
            }
        }
        open_uses
    }

    pub(in crate::types) fn open_uses(&self) -> &[OpenUse] {
        &self.open_uses
    }
}

#[cfg(test)]
mod tests {
    use super::SchemeLiterals;
    use crate::core::PrimitiveType;
    use crate::source::{SourceId, Span};
    use crate::types::open_literals::LiteralKind;
    use crate::types::open_literals::WrittenNumber;
    use crate::types::unifier::Unifier;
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
            self.literals.settle_open_uses(&self.unifier);
            !self.literals.open_uses().is_empty()
        }

        fn number_met_by_a_use_of(kind: LiteralKind) -> Option<LiteralKind> {
            let mut fixture = Self::new();
            let number = fixture.unifier.fresh_literal(kind);
            let span = Span::new(SourceId::new(0), 0..1);
            fixture
                .literals
                .record_number(&number, WrittenNumber { kind, span });
            fixture.use_literal_as(&number);
            fixture.literals.settle_open_uses(&fixture.unifier);
            fixture.literals.open_uses()[0].number()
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

    #[test]
    fn an_open_use_keeps_the_kind_of_the_number_it_meets() {
        for kind in [LiteralKind::Integer, LiteralKind::Float] {
            assert_eq!(
                SchemeLiteralsFixture::number_met_by_a_use_of(kind),
                Some(kind)
            );
        }
    }
}
