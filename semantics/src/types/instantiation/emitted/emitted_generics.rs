use rustc_hash::FxHashMap;

use crate::types::instantiation::TypeShape;
use crate::types::ty::{GenericId, Type, Unborrowed};

#[derive(Default)]
pub(in crate::types::instantiation) struct EmittedGenerics {
    bound: FxHashMap<GenericId, Type>,
}

impl EmittedGenerics {
    pub(in crate::types::instantiation) fn filled_in<'t>(
        declared: &Type,
        checked: &Type,
        passed: impl Iterator<Item = (&'t Type, &'t Type)>,
    ) -> Type {
        let mut generics = Self::default();
        for (declared, passed) in passed {
            generics.pass(declared, passed);
        }
        generics.settle(declared, checked);
        generics.fill(declared)
    }

    fn pass(&mut self, declared: &Type, passed: &Type) {
        match (declared, passed) {
            (Type::Generic(generic), _) => {
                let passed = passed.without_written_lifetimes();
                self.bound.entry(*generic).or_insert(passed);
            }
            (Type::Ref(_, declared) | Type::Mut(_, declared), _) => {
                self.pass(declared, passed.referent());
            }
            _ => self.pass_parts(declared, Unborrowed::of(passed)),
        }
    }

    fn settle(&mut self, declared: &Type, checked: &Type) {
        let mut settled = Self::default();
        settled.pass(declared, checked);
        for (generic, checked) in settled.bound {
            let without_references = TypeShape::of(&checked).without_references();
            let is_told = self.bound.get(&generic).is_some_and(|emitted| {
                TypeShape::of(emitted).without_references() == without_references
            });
            if !is_told {
                self.bound.insert(generic, without_references);
            }
        }
    }

    fn fill(&self, declared: &Type) -> Type {
        declared.without_written_lifetimes().substitute(&self.bound)
    }

    fn pass_parts(&mut self, declared: &Type, passed: &Type) {
        let (declared_parts, passed_parts) = (declared.parts(), passed.parts());
        for (declared, passed) in declared_parts.into_iter().zip(passed_parts) {
            self.pass(declared, passed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedGenerics;
    use crate::core::BindingId;
    use crate::types::ty::{GenericId, Type};

    #[test]
    fn a_generic_that_no_argument_tells_takes_its_checked_type_without_references() {
        let list_of = |item| Type::Named(BindingId::from_index(0), vec![item]);
        let declared = list_of(Type::Generic(GenericId::new(0)));
        let checked = list_of(Type::shared(Type::unit()));
        let filled = EmittedGenerics::filled_in(&declared, &checked, std::iter::empty());
        assert_eq!(filled, list_of(Type::unit()));
    }
}
