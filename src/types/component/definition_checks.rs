use rustc_hash::FxHashMap;

use super::{ComponentCheck, ComponentContext, ComponentProbes, DefinitionContext};
use crate::core::BindingId;
use crate::types::TypedDefinition;
use crate::types::collection_capabilities::{CollectionReports, DeclarationLowerings};
use crate::types::definition_order::DefinitionOrder;
use crate::types::field_copies::{CopyCheck, CopyCheckContext};
use crate::types::graph::{Definition, DefinitionGraph};
use crate::types::impl_absorption::ImplAbsorption;
use crate::types::rust_scheme_context::RustSchemeContext;

pub(in crate::types) struct DefinitionChecks<'c, C, Probes> {
    context: &'c mut C,
    graph: &'c DefinitionGraph<'c>,
    probes: &'c mut Probes,
}

impl<'c, C, Probes> DefinitionChecks<'c, C, Probes>
where
    C: ComponentContext
        + CollectionReports
        + CopyCheckContext
        + DeclarationLowerings
        + DefinitionContext
        + RustSchemeContext,
    Probes: ComponentProbes<C>,
{
    pub(in crate::types) fn new(
        context: &'c mut C,
        graph: &'c DefinitionGraph<'c>,
        probes: &'c mut Probes,
    ) -> Self {
        Self {
            context,
            graph,
            probes,
        }
    }

    pub(in crate::types) fn check(
        &mut self,
        entry_function: Option<BindingId>,
        absorption: &mut ImplAbsorption,
    ) -> FxHashMap<BindingId, TypedDefinition> {
        let unchecked = (self.graph.dependencies()).unchecked(entry_function.as_slice());
        self.context.schemes_mut().order = DefinitionOrder::new(unchecked, entry_function);
        let by_binding: FxHashMap<BindingId, &Definition> = (self.graph.definitions().iter())
            .map(|definition| (definition.binding, definition))
            .collect();
        let mut typed = FxHashMap::default();
        for component in self.graph.components() {
            let members = self.checked_members(component, &by_binding);
            let bindings: Vec<BindingId> = members.iter().map(|member| member.binding).collect();
            if self.fail_when_blocked(&bindings) {
                continue;
            }
            self.probes.probe_unchecked(self.context, &members);
            typed.extend(self.check_component(&members, &bindings));
            self.probes.note_checked(self.context, &members);
            let finished = absorption.finish_methods(&bindings);
            self.context.absorb_impls(&finished, &typed, absorption);
        }
        typed
    }

    fn checked_members(
        &self,
        component: &[BindingId],
        by_binding: &FxHashMap<BindingId, &'c Definition<'c>>,
    ) -> Vec<&'c Definition<'c>> {
        let order = &self.context.schemes().order;
        component
            .iter()
            .filter(|binding| !order.is_unchecked(**binding))
            .map(|binding| by_binding[binding])
            .collect()
    }

    fn fail_when_blocked(&mut self, bindings: &[BindingId]) -> bool {
        let outcomes = &mut self.context.schemes_mut().outcomes;
        outcomes.fail_when_blocked(self.graph.dependencies(), bindings)
    }

    fn check_component(
        &mut self,
        members: &[&Definition],
        bindings: &[BindingId],
    ) -> Vec<(BindingId, TypedDefinition)> {
        let reported_before = self.context.reported_count();
        let typed = ComponentCheck::new(self.context, members).check();
        CopyCheck::new(self.context).start(members);
        let reported_errors = self.context.reported_count() - reported_before;
        let outcomes = &mut self.context.schemes_mut().outcomes;
        outcomes.finish_group(self.graph.dependencies(), bindings, reported_errors);
        typed
    }
}
