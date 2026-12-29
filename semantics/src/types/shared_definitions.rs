use rustc_hash::FxHashSet;

use super::bound_links::BoundLinks;
use super::dependency_graph::DependencyGraph;
use super::schemes::Schemes;
use super::ty::TypeVar;
use super::type_variables::TypeVariables;

pub(super) struct SharedDefinitions<'d> {
    schemes: &'d Schemes,
    dependencies: &'d DependencyGraph,
}

impl<'d> SharedDefinitions<'d> {
    pub(super) fn new(schemes: &'d Schemes, dependencies: &'d DependencyGraph) -> Self {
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
