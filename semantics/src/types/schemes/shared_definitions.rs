use rustc_hash::FxHashSet;

use super::schemes::Schemes;
use crate::types::bound_links::BoundLinks;
use crate::types::program::DependencyGraph;
use crate::types::ty::TypeVar;
use crate::types::unification::TypeVariables;

pub(in crate::types) struct SharedDefinitions<'d> {
    schemes: &'d Schemes,
    dependencies: &'d DependencyGraph,
}

impl<'d> SharedDefinitions<'d> {
    pub(in crate::types) fn new(schemes: &'d Schemes, dependencies: &'d DependencyGraph) -> Self {
        Self {
            schemes,
            dependencies,
        }
    }

    pub(in crate::types) fn dependencies(&self) -> &'d DependencyGraph {
        self.dependencies
    }

    pub(in crate::types) fn tied_variables(
        &self,
        links: &BoundLinks,
        variables: TypeVariables,
    ) -> FxHashSet<TypeVar> {
        links.reached_from(self.open_variables(variables))
    }

    fn open_variables(&self, variables: TypeVariables) -> Vec<TypeVar> {
        let open_variables = self.schemes.settled().flat_map(|(definition, scheme)| {
            let open = variables.free_in(&scheme.body).into_iter();
            open.map(move |variable| (definition, variable))
        });
        open_variables
            .filter(|(definition, _)| self.dependencies.is_shared(*definition))
            .map(|(_, variable)| variable)
            .collect()
    }
}
