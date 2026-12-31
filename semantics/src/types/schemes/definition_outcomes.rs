use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::program::DependencyGraph;

#[derive(Clone, Default)]
pub(in crate::types) struct DefinitionOutcomes {
    failed: FxHashSet<BindingId>,
    after_errors: FxHashSet<BindingId>,
    unreached: Rc<FxHashSet<BindingId>>,
}

impl DefinitionOutcomes {
    pub(in crate::types) fn new(unreached: Rc<FxHashSet<BindingId>>) -> Self {
        Self {
            unreached,
            ..Self::default()
        }
    }

    pub(in crate::types) fn fail(&mut self, bindings: impl IntoIterator<Item = BindingId>) {
        self.failed.extend(bindings);
    }

    pub(in crate::types) fn fail_when_blocked(
        &mut self,
        dependencies: &DependencyGraph,
        group: &[BindingId],
    ) -> bool {
        let blocked = self.is_blocked(dependencies, group);
        if blocked {
            self.fail(group.iter().copied());
        }
        blocked
    }

    pub(in crate::types) fn finish_group(
        &mut self,
        dependencies: &DependencyGraph,
        group: &[BindingId],
        reported_errors: usize,
    ) {
        self.note_group_after_errors(dependencies, group, reported_errors);
        self.fail_group_when_a_member_failed(group);
    }

    pub(in crate::types) fn follows_reported_error(&self, binding: BindingId) -> bool {
        self.after_errors.contains(&binding)
    }

    pub(in crate::types) fn is_unreached(&self, binding: BindingId) -> bool {
        self.unreached.contains(&binding)
    }

    fn is_blocked(&self, dependencies: &DependencyGraph, group: &[BindingId]) -> bool {
        self.has_failed_member(group) || dependencies.directly_depends_on_any(group, &self.failed)
    }

    fn note_group_after_errors(
        &mut self,
        dependencies: &DependencyGraph,
        group: &[BindingId],
        reported_errors: usize,
    ) {
        if reported_errors > 0 || dependencies.directly_depends_on_any(group, &self.after_errors) {
            self.after_errors.extend(group);
        }
    }

    fn fail_group_when_a_member_failed(&mut self, group: &[BindingId]) {
        if self.has_failed_member(group) {
            self.failed.extend(group);
        }
    }

    fn has_failed_member(&self, group: &[BindingId]) -> bool {
        group.iter().any(|binding| self.failed.contains(binding))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::DefinitionOutcomes;
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedSource;
    use crate::types::DefinitionGraph;

    struct CallChain {
        source: TypedSource,
        outcomes: DefinitionOutcomes,
    }

    impl CallChain {
        const SOURCE: &str = "(defn last-step () 1)\n\
                              (defn middle-step () (last-step))\n\
                              (defn first-step () (middle-step))\n\
                              (defn even-step (n) (if (= n 0) (last-step) (odd-step (- n 1))))\n\
                              (defn odd-step (n) (even-step (- n 1)))\n\
                              (defn calls-even () (even-step 2))\n\
                              (defn calls-odd () (odd-step 3))\n";
        const NO_ERRORS: usize = 0;
        const ONE_ERROR: usize = 1;

        fn new() -> Self {
            Self {
                source: TypedSource::expand(Self::SOURCE),
                outcomes: DefinitionOutcomes::default(),
            }
        }

        fn last(&self) -> BindingId {
            self.source.binding_named("last-step")
        }

        fn middle(&self) -> BindingId {
            self.source.binding_named("middle-step")
        }

        fn first(&self) -> BindingId {
            self.source.binding_named("first-step")
        }

        fn recursive_pair(&self) -> [BindingId; 2] {
            [
                self.source.binding_named("even-step"),
                self.source.binding_named("odd-step"),
            ]
        }

        fn is_blocked(&self, binding: BindingId) -> bool {
            let graph = DefinitionGraph::of(self.source.program());
            self.outcomes.is_blocked(graph.dependencies(), &[binding])
        }

        fn fail_when_blocked(&mut self, group: &[BindingId]) -> bool {
            let graph = DefinitionGraph::of(self.source.program());
            self.outcomes.fail_when_blocked(graph.dependencies(), group)
        }

        fn finish(&mut self, group: &[BindingId], reported_errors: usize) {
            let graph = DefinitionGraph::of(self.source.program());
            self.outcomes
                .finish_group(graph.dependencies(), group, reported_errors);
        }
    }

    #[test]
    fn a_failed_definition_is_blocked() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        assert!(chain.is_blocked(chain.last()));
    }

    #[test]
    fn a_direct_caller_of_a_failed_definition_is_blocked() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        assert!(chain.is_blocked(chain.middle()));
    }

    #[test]
    fn a_caller_two_calls_from_a_failure_is_not_blocked() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        assert!(!chain.is_blocked(chain.first()));
    }

    #[test]
    fn a_blocked_group_fails_and_blocks_its_own_callers() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        assert!(chain.fail_when_blocked(&[chain.middle()]));
        assert!(chain.is_blocked(chain.first()));
    }

    #[test]
    fn a_blocked_group_fails_every_member() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        assert!(chain.fail_when_blocked(&chain.recursive_pair()));
        assert!(chain.is_blocked(chain.source.binding_named("calls-even")));
        assert!(chain.is_blocked(chain.source.binding_named("calls-odd")));
    }

    #[test]
    fn a_group_that_is_not_blocked_does_not_fail() {
        let mut chain = CallChain::new();
        assert!(!chain.fail_when_blocked(&[chain.middle()]));
        assert!(!chain.is_blocked(chain.first()));
    }

    #[test]
    fn a_group_with_one_failed_member_fails_whole() {
        let mut chain = CallChain::new();
        chain.outcomes.fail([chain.last()]);
        chain.finish(&[chain.last(), chain.first()], CallChain::NO_ERRORS);
        assert!(chain.is_blocked(chain.first()));
    }

    #[test]
    fn a_group_without_a_failed_member_stays_checkable() {
        let mut chain = CallChain::new();
        chain.finish(&[chain.first()], CallChain::NO_ERRORS);
        assert!(!chain.is_blocked(chain.first()));
    }

    #[test]
    fn a_group_that_reported_an_error_follows_it() {
        let mut chain = CallChain::new();
        chain.finish(&[chain.last()], CallChain::ONE_ERROR);
        assert!(chain.outcomes.follows_reported_error(chain.last()));
    }

    #[test]
    fn a_clean_group_does_not_follow_an_error() {
        let mut chain = CallChain::new();
        chain.finish(&[chain.last()], CallChain::NO_ERRORS);
        assert!(!chain.outcomes.follows_reported_error(chain.last()));
    }

    #[test]
    fn a_direct_caller_of_a_group_after_errors_follows_them() {
        let mut chain = CallChain::new();
        chain.finish(&[chain.last()], CallChain::ONE_ERROR);
        chain.finish(&[chain.middle()], CallChain::NO_ERRORS);
        assert!(chain.outcomes.follows_reported_error(chain.middle()));
    }

    #[test]
    fn a_definition_the_graph_left_unreached_is_unreached() {
        let chain = CallChain::new();
        let outcomes = DefinitionOutcomes::new(Rc::new(FxHashSet::from_iter([chain.last()])));
        assert!(outcomes.is_unreached(chain.last()));
        assert!(!outcomes.is_unreached(chain.first()));
    }
}
