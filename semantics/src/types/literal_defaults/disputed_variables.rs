use rustc_hash::FxHashMap;

use super::disputed_literals::DisputedLiterals;
use crate::core::{BindingId, FloatingTrait, NumberTrait};
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct DisputedVariables<'a> {
    disputed: &'a DisputedLiterals,
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> DisputedVariables<'a> {
    pub(in crate::types) fn new(
        disputed: &'a DisputedLiterals,
        unifier: &'a Unifier,
        traits: &'a TraitTable,
    ) -> Self {
        Self {
            disputed,
            unifier,
            traits,
        }
    }

    pub(in crate::types) fn bounds_in<'t>(
        &self,
        members: impl Iterator<Item = (BindingId, &'t Type)>,
    ) -> FxHashMap<TypeVar, Bound> {
        members
            .flat_map(|(member, inferred)| {
                (self.disputed).variables_of(member, &self.unifier.resolve(inferred))
            })
            .filter_map(|var| Some((var, self.number_bound(var)?)))
            .collect()
    }

    fn number_bound(&self, var: TypeVar) -> Option<Bound> {
        let path = match self.unifier.literal_kind(var)? {
            LiteralKind::Integer => NumberTrait::PATH,
            LiteralKind::Float => FloatingTrait::PATH,
            LiteralKind::Text | LiteralKind::Boolean => return None,
        };
        let declared = self.traits.with_paths(&[path]);
        declared.first().copied().map(Bound::plain)
    }
}

#[cfg(test)]
mod tests {
    use super::DisputedVariables;
    use crate::core::{BindingId, FloatingTrait, NumberTrait};
    use crate::types::literal_defaults::DisputedLiterals;
    use crate::types::ty::{Bound, Type};
    use crate::types::unifier::{LiteralKind, Unifier};
    use crate::types::{LoweredRows, RustTrait, TraitTable};

    struct NumberTraitsFixture {
        traits: TraitTable,
    }

    impl NumberTraitsFixture {
        const NUMBER: BindingId = BindingId::from_index(0);
        const FLOATING: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            let mut traits = TraitTable::default();
            traits.add(Self::NUMBER, Self::rust_trait(NumberTrait::PATH));
            traits.add(Self::FLOATING, Self::rust_trait(FloatingTrait::PATH));
            Self { traits }
        }

        fn rust_trait(path: &str) -> RustTrait {
            RustTrait::written(path.into(), None, LoweredRows::new(Vec::new(), Vec::new()))
        }

        fn bound_of(&self, kind: LiteralKind) -> Option<Bound> {
            let mut unifier = Unifier::default();
            let Type::Var(literal) = unifier.fresh_literal(kind) else {
                panic!("a fresh literal is a variable");
            };
            let disputed = DisputedLiterals::default();
            DisputedVariables::new(&disputed, &unifier, &self.traits).number_bound(literal)
        }
    }

    #[test]
    fn a_number_literal_takes_the_bound_of_its_kind() {
        let fixture = NumberTraitsFixture::new();
        assert_eq!(
            fixture.bound_of(LiteralKind::Integer),
            Some(Bound::plain(NumberTraitsFixture::NUMBER))
        );
        assert_eq!(
            fixture.bound_of(LiteralKind::Float),
            Some(Bound::plain(NumberTraitsFixture::FLOATING))
        );
    }

    #[test]
    fn a_text_or_boolean_literal_takes_no_number_bound() {
        let fixture = NumberTraitsFixture::new();
        assert_eq!(fixture.bound_of(LiteralKind::Text), None);
        assert_eq!(fixture.bound_of(LiteralKind::Boolean), None);
    }
}
