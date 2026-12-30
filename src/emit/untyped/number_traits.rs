use crate::core::{BindingId, PrimitiveType};
use crate::types::{Implementor, Type, TypeVar, TypedProgram};

pub(in crate::emit) struct NumberTraits<'a> {
    program: &'a TypedProgram,
}

impl<'a> NumberTraits<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::emit) fn pair_equal_numbers(
        &self,
        mut traits: impl Iterator<Item = BindingId>,
    ) -> bool {
        traits.all(|rust_trait| self.pairs_equal_numbers(rust_trait))
    }

    fn pairs_equal_numbers(&self, rust_trait: BindingId) -> bool {
        let any_type = Type::Var(TypeVar::new(0));
        let table = self.program.declarations.traits().table();
        table
            .rows(rust_trait)
            .candidate_rows(&any_type)
            .all(Self::keeps_numbers_equal)
    }

    fn keeps_numbers_equal(row: &Implementor) -> bool {
        match (&row.scheme.body, &row.argument) {
            (Type::Primitive(number), Some(argument)) if Self::is_number(*number) => match argument
            {
                Type::Var(_) | Type::Generic(_) => false,
                Type::Primitive(other) => other == number || !Self::is_number(*other),
                _ => true,
            },
            _ => true,
        }
    }

    fn is_number(primitive: PrimitiveType) -> bool {
        primitive.is_integer() || primitive.is_float()
    }

    pub(in crate::emit) fn are_one_number<'t>(mut types: impl Iterator<Item = &'t Type>) -> bool {
        match types.next() {
            Some(first @ Type::Primitive(number)) if Self::is_number(*number) => {
                types.all(|ty| ty == first)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NumberTraits;
    use crate::core::PrimitiveType;
    use crate::types::Type;

    #[test]
    fn types_are_one_number_only_if_each_is_the_first_one() {
        let int = Type::Primitive(PrimitiveType::I64);
        let byte = Type::Primitive(PrimitiveType::U8);
        assert!(NumberTraits::are_one_number([&int, &int].into_iter()));
        assert!(!NumberTraits::are_one_number([&int, &byte].into_iter()));
        assert!(!NumberTraits::are_one_number(
            [&Type::unit(), &Type::unit()].into_iter()
        ));
    }
}
