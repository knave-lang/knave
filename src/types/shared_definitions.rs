use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_links::BoundLinks;
use super::dependency_graph::DependencyGraph;
use super::ty::{Scheme, TypeVar};
use super::type_variables::TypeVariables;
use crate::core::BindingId;

pub(super) struct SharedDefinitions<'d> {
    schemes: &'d FxHashMap<BindingId, Scheme>,
    dependencies: &'d DependencyGraph,
}

impl<'d> SharedDefinitions<'d> {
    pub(super) fn new(
        schemes: &'d FxHashMap<BindingId, Scheme>,
        dependencies: &'d DependencyGraph,
    ) -> Self {
        Self {
            schemes,
            dependencies,
        }
    }

    pub(super) fn dependencies(&self) -> &'d DependencyGraph {
        self.dependencies
    }

    pub(super) fn tied_variables(
        &self,
        links: &BoundLinks,
        variables: TypeVariables,
    ) -> FxHashSet<TypeVar> {
        links.reached_from(self.open_variables(variables))
    }

    fn open_variables(&self, variables: TypeVariables) -> Vec<TypeVar> {
        let open_variables = self.schemes.iter().flat_map(|(definition, scheme)| {
            let open = variables.free_in(&scheme.body).into_iter();
            open.map(|variable| (*definition, variable))
        });
        open_variables
            .filter(|(definition, _)| self.dependencies.is_shared(*definition))
            .map(|(_, variable)| variable)
            .collect()
    }
}
