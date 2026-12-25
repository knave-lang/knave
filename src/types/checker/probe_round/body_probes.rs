use rustc_hash::FxHashSet;

use super::body_probe::BodyProbe;
use crate::core::BindingId;
use crate::types::checker::TypeChecker;
use crate::types::component::ComponentProbes;
use crate::types::dependency_graph::DependencyGraph;
use crate::types::graph::Definition;
use crate::types::type_variables::TypeVariables;

pub(super) struct BodyProbes<'p> {
    candidates: &'p FxHashSet<BindingId>,
    dependencies: &'p DependencyGraph,
    unprobed_callees: FxHashSet<BindingId>,
    failing: Vec<BindingId>,
}

impl<'p> BodyProbes<'p> {
    pub(super) fn new(
        candidates: &'p FxHashSet<BindingId>,
        dependencies: &'p DependencyGraph,
        copying: &FxHashSet<BindingId>,
    ) -> Self {
        Self {
            candidates,
            dependencies,
            unprobed_callees: copying.clone(),
            failing: Vec::new(),
        }
    }

    pub(super) fn into_failing(self) -> Vec<BindingId> {
        self.failing
    }

    fn only_candidate<'d>(&self, members: &[&'d Definition<'d>]) -> Option<&'d Definition<'d>> {
        let mut candidates =
            (members.iter().copied()).filter(|member| self.candidates.contains(&member.binding));
        candidates.next().filter(|_| candidates.next().is_none())
    }

    fn depends_on_an_unprobed_callee(&self, members: &[&Definition]) -> bool {
        let bindings: Vec<BindingId> = members.iter().map(|member| member.binding).collect();
        (self.dependencies).directly_depends_on_any(&bindings, &self.unprobed_callees)
    }

    fn has_open_type(checker: &TypeChecker, definition: BindingId) -> bool {
        let variables = TypeVariables::new(&checker.unifier);
        let scheme = checker.schemes.schemes.scheme(definition);
        scheme.is_some_and(|scheme| !variables.free_in(&scheme.body).is_empty())
    }
}

impl ComponentProbes<TypeChecker> for BodyProbes<'_> {
    fn probe_unchecked(&mut self, checker: &mut TypeChecker, members: &[&Definition]) {
        if let Some(candidate) = self.only_candidate(members)
            && !self.depends_on_an_unprobed_callee(members)
            && BodyProbe::new(checker, members).fails_undeclared(candidate)
        {
            self.failing.push(candidate.binding);
        }
    }

    fn note_checked(&mut self, checker: &TypeChecker, members: &[&Definition]) {
        let bindings = members.iter().map(|member| member.binding);
        (self.unprobed_callees)
            .extend(bindings.filter(|binding| Self::has_open_type(checker, *binding)));
    }
}
