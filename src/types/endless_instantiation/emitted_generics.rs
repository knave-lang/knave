use rustc_hash::FxHashMap;

use super::TypeShape;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

#[derive(Default)]
pub(super) struct EmittedGenerics {
    bound: FxHashMap<GenericId, Type>,
    is_partial: bool,
}

impl EmittedGenerics {
    pub(super) fn filled_in<'t>(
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
        let is_as_checked = !self.is_partial && self.agrees_with(&settled);
        for (generic, checked) in settled.bound {
            let without_references = TypeShape::of(&checked).without_references();
            let is_told = self.bound.get(&generic).is_some_and(|emitted| {
                TypeShape::of(emitted).without_references() == without_references
            });
            if is_as_checked {
                self.bound.insert(generic, checked);
            } else if !is_told {
                self.bound.insert(generic, without_references);
            }
        }
    }

    fn agrees_with(&self, checked: &Self) -> bool {
        self.bound.iter().all(|(generic, emitted)| {
            let checked = checked.bound.get(generic);
            checked.is_none_or(|checked| checked == emitted)
        })
    }

    fn fill(&self, declared: &Type) -> Type {
        declared.without_written_lifetimes().substitute(&self.bound)
    }

    fn pass_parts(&mut self, declared: &Type, passed: &Type) {
        let (declared_parts, passed_parts) = (declared.parts(), passed.parts());
        self.is_partial |= declared_parts.len() != passed_parts.len();
        for (declared, passed) in declared_parts.into_iter().zip(passed_parts) {
            self.pass(declared, passed);
        }
    }
}
