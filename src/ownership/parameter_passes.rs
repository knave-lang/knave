use rustc_hash::FxHashMap;

use super::carried_closures::CarriedClosures;
use super::closure_use_search::ClosureUseSearch;
use super::pass_graph::PassGraph;
use crate::core::BindingId;
use crate::types::{ClosureKind, TypedModule, TypedProgram};

#[derive(Default)]
pub struct ParameterPasses {
    pub(super) carried: CarriedClosures,
    pub(super) graph: PassGraph,
    pub(super) alias_origins: FxHashMap<BindingId, BindingId>,
}

impl ParameterPasses {
    pub(super) fn of(
        search: ClosureUseSearch<'_>,
        written: &FxHashMap<BindingId, ClosureKind>,
    ) -> Self {
        let unwritten = (search.parameters()).filter(|parameter| !written.contains_key(parameter));
        let carried = CarriedClosures::of(search.uses(), unwritten);
        let graph = PassGraph::of(search.uses(), |parameter| {
            !written.contains_key(&parameter) && !carried.contains(parameter)
        });
        Self {
            carried,
            graph,
            alias_origins: search.into_alias_origins(),
        }
    }

    pub(super) fn taken_by_functions(
        mut self,
        program: &TypedProgram,
        modules: &[TypedModule],
    ) -> Self {
        self.carried = self.carried.taken_by_functions(program, modules);
        self
    }
}
