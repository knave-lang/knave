use rustc_hash::{FxHashMap, FxHashSet};

use super::ty::{GenericId, Type};

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations {
    types: FxHashMap<GenericId, Type>,
    undecided: FxHashSet<GenericId>,
}

impl SingleInstantiations {
    pub fn new(types: FxHashMap<GenericId, Type>, undecided: FxHashSet<GenericId>) -> Self {
        Self { types, undecided }
    }

    pub fn type_of(&self, generic: GenericId) -> Option<&Type> {
        self.types.get(&generic)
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
        (self.undecided.iter()).any(|generic| ty.mentions(*generic))
    }

    pub fn is_undecided(&self, generic: GenericId) -> bool {
        self.undecided.contains(&generic)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::SingleInstantiations;
    use crate::types::{GenericId, Type};

    #[test]
    fn only_a_type_that_mentions_an_undecided_variable_is_left_undecided() {
        let [undecided, other] = [0, 1].map(GenericId::new);
        let instantiations =
            SingleInstantiations::new(FxHashMap::default(), FxHashSet::from_iter([undecided]));
        let left = [undecided, other]
            .map(|generic| instantiations.leave_undecided(&Type::Generic(generic)));
        assert_eq!(left, [true, false]);
    }
}
