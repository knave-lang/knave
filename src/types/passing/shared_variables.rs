use rustc_hash::{FxHashMap, FxHashSet};

use super::SharedGroup;
use crate::types::traits::TraitArguments;
use crate::types::unifier::Unifier;
use crate::types::{TraitTable, Type, TypeVar};

pub(in crate::types) struct SharedVariables {
    groups: Vec<SharedGroup>,
    positions: FxHashSet<usize>,
}

#[derive(Default)]
struct VariableLinks {
    parents: FxHashMap<TypeVar, TypeVar>,
}

impl VariableLinks {
    fn link(&mut self, left: TypeVar, right: TypeVar) {
        let left = self.find(left);
        let right = self.find(right);
        if left != right {
            self.parents.insert(left, right);
        }
    }

    fn find(&mut self, var: TypeVar) -> TypeVar {
        let parent = *self.parents.entry(var).or_insert(var);
        if parent == var {
            return var;
        }
        let root = self.find(parent);
        self.parents.insert(var, root);
        root
    }
}

impl SharedVariables {
    pub(in crate::types) fn of(
        parameters: &[Type],
        unifier: &Unifier,
        traits: &TraitTable,
    ) -> Self {
        let whole: Vec<Option<TypeVar>> = parameters
            .iter()
            .map(|parameter| match unifier.shallow(parameter) {
                Type::Var(var) => Some(var),
                _ => None,
            })
            .collect();
        let mut links = Self::links(&whole, unifier, traits);
        let mut groups: Vec<SharedGroup> = Vec::new();
        for (position, whole) in whole.iter().enumerate() {
            let Some(var) = whole else {
                continue;
            };
            let root = links.find(*var);
            let group = Self::group_of(&mut groups, root);
            group.add_position(*var, position);
        }
        groups.retain(|group| group.positions().count() > 1);
        let positions = groups.iter().flat_map(SharedGroup::positions).collect();
        Self { groups, positions }
    }

    fn links(whole: &[Option<TypeVar>], unifier: &Unifier, traits: &TraitTable) -> VariableLinks {
        let mut links = VariableLinks::default();
        let arguments = TraitArguments::of(traits);
        for var in whole.iter().flatten() {
            for bound in unifier.bounds(*var) {
                let argument = bound
                    .argument
                    .as_ref()
                    .map(|argument| unifier.shallow(argument));
                if let Some(Type::Var(linked)) = argument
                    && arguments.links(bound.binding)
                {
                    links.link(*var, linked);
                }
            }
        }
        links
    }

    fn group_of(groups: &mut Vec<SharedGroup>, root: TypeVar) -> &mut SharedGroup {
        match groups.iter().position(|group| group.root() == root) {
            Some(position) => &mut groups[position],
            None => {
                groups.push(SharedGroup::new(root));
                groups.last_mut().expect("the group was just added")
            }
        }
    }

    pub(in crate::types) fn contains(&self, position: usize) -> bool {
        self.positions.contains(&position)
    }

    pub(in crate::types) fn groups(&self) -> &[SharedGroup] {
        &self.groups
    }
}

#[cfg(test)]
mod tests {
    use super::SharedVariables;
    use crate::types::TraitTable;
    use crate::types::ty::Type;
    use crate::types::unifier::Unifier;

    #[test]
    fn contains_only_the_positions_that_share_a_variable() {
        let mut unifier = Unifier::default();
        let shared = unifier.fresh();
        let parameters = [shared.clone(), Type::bool(), shared, unifier.fresh()];
        let variables = SharedVariables::of(&parameters, &unifier, &TraitTable::default());
        assert!(variables.contains(0) && variables.contains(2));
        assert!(!variables.contains(1) && !variables.contains(3));
    }
}
