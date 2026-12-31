use rustc_hash::{FxHashMap, FxHashSet};

use super::ty::{GenericId, Type};
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations {
    types: FxHashMap<GenericId, Type>,
    undecided: FxHashSet<GenericId>,
    pinned: FxHashSet<BindingId>,
}

impl SingleInstantiations {
    pub fn new(types: FxHashMap<GenericId, Type>, undecided: FxHashSet<GenericId>) -> Self {
        Self {
            types,
            undecided,
            pinned: FxHashSet::default(),
        }
    }

    pub fn with_pinned(self, pinned: FxHashSet<BindingId>) -> Self {
        Self { pinned, ..self }
    }

    pub fn type_of(&self, generic: GenericId) -> Option<&Type> {
        self.types.get(&generic)
    }

    pub fn is_pinned(&self, function: BindingId) -> bool {
        self.pinned.contains(&function)
    }

    pub fn settle_references_of(&self, ty: &Type) -> bool {
        match ty.innermost_referent() {
            Type::Generic(generic) => self.types.contains_key(generic),
            _ => true,
        }
    }

    pub fn instantiated(&self, ty: &Type) -> Type {
        ty.substitute(&self.types)
    }

    pub fn leave_undecided(&self, ty: &Type) -> bool {
        match ty {
            Type::Generic(generic) => self.undecided.contains(generic),
            _ => (ty.parts().into_iter()).any(|part| self.leave_undecided(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::SingleInstantiations;
    use crate::types::{GenericId, Lifetime, Type};

    #[test]
    fn only_a_type_that_mentions_an_undecided_variable_is_left_undecided() {
        let [undecided, other] = [0, 1].map(GenericId::new);
        let instantiations =
            SingleInstantiations::new(FxHashMap::default(), FxHashSet::from_iter([undecided]));
        let left = [undecided, other].map(|generic| {
            let variable = Type::Generic(generic);
            let reference = Type::Ref(Lifetime::Elided, Box::new(variable.clone()));
            [variable, reference].map(|ty| instantiations.leave_undecided(&ty))
        });
        assert_eq!(left, [[true, true], [false, false]]);
    }
}
