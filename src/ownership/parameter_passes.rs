use rustc_hash::FxHashMap;

use super::carried_closures::CarriedClosures;
use super::closure_use_search::ClosureUseSearch;
use super::held_closures::ParameterKinds;
use super::pass_graph::PassGraph;
use crate::core::BindingId;
use crate::types::{ClosureKind, TypedModule, TypedProgram};

#[derive(Default)]
pub struct ParameterPasses {
    carried: CarriedClosures,
    graph: PassGraph,
    alias_origins: FxHashMap<BindingId, BindingId>,
    widest: ParameterKinds,
}

impl ParameterPasses {
    pub(super) fn of(
        search: ClosureUseSearch<'_>,
        written: &FxHashMap<BindingId, ClosureKind>,
    ) -> Self {
        let unwritten = (search.parameters()).filter(|parameter| !written.contains_key(parameter));
        let carried = CarriedClosures::of(search.uses(), unwritten);
        let graph = PassGraph::of(search.uses(), |parameter| !written.contains_key(&parameter));
        Self {
            carried,
            graph,
            alias_origins: search.into_alias_origins(),
            widest: ParameterKinds::default(),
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

    pub(super) fn carried(&self) -> &CarriedClosures {
        &self.carried
    }

    pub(super) fn graph(&self) -> &PassGraph {
        &self.graph
    }

    pub(super) fn widest(&self) -> &ParameterKinds {
        &self.widest
    }

    pub(super) fn replace_widest(&mut self, widest: ParameterKinds) {
        self.widest = widest;
    }

    pub(super) fn origin(&self, binding: BindingId) -> BindingId {
        self.alias_origins.get(&binding).copied().unwrap_or(binding)
    }
}
