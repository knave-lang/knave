use rustc_hash::FxHashMap;

use super::bounds::ImpliedBounds;
use super::check_mode::CheckMode;
use super::component_types::ComponentTypes;
use super::definition_order::DefinitionOrder;
use super::definition_outcomes::DefinitionOutcomes;
use super::dependency_graph::DependencyGraph;
use super::schemes::Schemes;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct SchemeEnvironment {
    pub(super) schemes: Schemes,
    pub(super) mode: CheckMode,
    pub(super) component: ComponentTypes,
    pub(super) order: DefinitionOrder,
    pub(super) outcomes: DefinitionOutcomes,
    pub(super) implied_bounds: ImpliedBounds,
}

impl SchemeEnvironment {
    pub(super) fn new(pinned: FxHashMap<BindingId, Type>, mode: CheckMode) -> Self {
        Self {
            schemes: Schemes::new(pinned),
            mode,
            ..Self::default()
        }
    }

    pub(super) fn is_blocked(&self, dependencies: &DependencyGraph, group: &[BindingId]) -> bool {
        !self.mode.is_trial() && self.outcomes.is_blocked(dependencies, group)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::SchemeEnvironment;
    use crate::types::check_mode::CheckMode;
    use crate::types::{DefinitionGraph, TypedSource};

    struct FailedCallee;

    impl FailedCallee {
        fn blocks_its_caller(mode: CheckMode) -> bool {
            let source = TypedSource::expand("(defn half (x) x) (defn main () (println (half 1)))");
            let graph = DefinitionGraph::of(source.program());
            let mut environment = SchemeEnvironment::new(FxHashMap::default(), mode);
            environment.outcomes.fail([source.binding_named("half")]);
            environment.is_blocked(graph.dependencies(), &[source.binding_named("main")])
        }
    }

    #[test]
    fn a_failed_callee_blocks_its_caller_in_the_program() {
        assert!(FailedCallee::blocks_its_caller(CheckMode::Program));
    }

    #[test]
    fn a_failed_callee_does_not_block_its_caller_in_a_trial() {
        assert!(!FailedCallee::blocks_its_caller(
            CheckMode::WithoutRefusedCalls
        ));
    }
}
