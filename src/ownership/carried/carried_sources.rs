use rustc_hash::{FxHashMap, FxHashSet};

use super::carried_type::CarriedType;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct CarriedSources {
    pub lifetimes: FxHashSet<Lifetime>,
    pub generics: FxHashMap<GenericId, CarriedType>,
    pub captures: FunctionCaptures,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum FunctionCaptures {
    #[default]
    Nothing,
    TheBorrow,
}

impl FunctionCaptures {
    pub fn hold_the_borrow(self) -> bool {
        self == Self::TheBorrow
    }
}

impl CarriedSources {
    pub fn is_empty(&self) -> bool {
        self.name_nothing() && !self.captures.hold_the_borrow()
    }

    pub fn name_nothing(&self) -> bool {
        self.lifetimes.is_empty() && self.generics.is_empty()
    }

    pub fn generic(&self, generic: GenericId) -> CarriedType {
        self.generics
            .get(&generic)
            .cloned()
            .unwrap_or(CarriedType::Free)
    }

    pub fn add_generic(&mut self, generic: GenericId, carried: &CarriedType) {
        if !carried.is_free() {
            let known = self.generic(generic);
            self.generics.insert(generic, known.merged(carried.clone()));
        }
    }

    pub fn absorb(&mut self, other: Self) {
        self.lifetimes.extend(other.lifetimes);
        (other.generics.iter()).for_each(|(generic, carried)| self.add_generic(*generic, carried));
    }

    pub fn add_mentioned(&mut self, declared: &Type) {
        if let Type::Generic(generic) = declared {
            self.generics.entry(*generic).or_insert(CarriedType::Whole);
        }
        self.lifetimes.extend(Self::written_lifetime(declared));
        (declared.parts().into_iter()).for_each(|part| self.add_mentioned(part));
    }

    pub fn are_mentioned_by(&self, declared: &Type) -> bool {
        matches!(declared, Type::Generic(generic) if self.generics.contains_key(generic))
            || Self::written_lifetime(declared)
                .is_some_and(|lifetime| self.lifetimes.contains(&lifetime))
            || (declared.parts().into_iter()).any(|part| self.are_mentioned_by(part))
    }

    fn written_lifetime(declared: &Type) -> Option<Lifetime> {
        declared
            .reference_lifetime()
            .filter(|lifetime| *lifetime != Lifetime::Elided)
    }
}
