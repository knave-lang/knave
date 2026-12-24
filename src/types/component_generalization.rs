use rustc_hash::FxHashSet;

use super::discharge_context::DischargeContext;
use super::discharge_rechecks::DischargeRechecks;
use super::forms::{TypeUnification, UnknownResolution};
use super::generalization_context::GeneralizationContext;
use super::generalized_parameters::GeneralizedParameters;
use super::obligation_discharge::ObligationDischarge;
use super::obligations::ObligationPass;
use super::ty::TypeVar;
use super::typed::TypedExpr;
use crate::core::BindingId;
use crate::source::Span;

pub(super) struct ComponentGeneralization<'c, C> {
    context: &'c mut C,
}

impl<'c, C> ComponentGeneralization<'c, C>
where
    C: GeneralizationContext
        + DischargeContext
        + DischargeRechecks
        + TypeUnification
        + UnknownResolution,
{
    pub(super) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(super) fn generalize_component(
        &mut self,
        members: &[(BindingId, &TypedExpr)],
        start: usize,
    ) {
        let Some((_, first)) = members.first() else {
            return;
        };
        let span = first.span;
        let vars = self.linked_vars(members, span);
        self.settle_entry_success(members, span);
        let pinnable = self.context.pinnable_variables().of(members);
        let rules = self.context.generalization_rules(pinnable);
        let parameters = GeneralizedParameters::new(members, &vars);
        ObligationDischarge::new(self.context).report_open_items(&parameters);
        self.context
            .generalization(span)
            .generalize(vars, start, &rules);
        ObligationDischarge::new(self.context).discharge_obligations(ObligationPass::Deferring);
    }

    fn linked_vars(&mut self, members: &[(BindingId, &TypedExpr)], span: Span) -> Vec<TypeVar> {
        let vars = self.component_vars(members);
        self.context.variable_linking().link(&vars, span);
        if self.context.variable_linking().share_reads(&vars, span) {
            ObligationDischarge::new(self.context).discharge_obligations(ObligationPass::Deferring);
            return self.linked_vars(members, span);
        }
        vars
    }

    fn component_vars(&self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let candidates = self.context.generalizable_variables().of(members);
        if candidates.is_empty() {
            return candidates;
        }
        let excluded = self.monomorphic_vars();
        candidates
            .into_iter()
            .filter(|var| !excluded.contains(var))
            .collect()
    }

    fn monomorphic_vars(&self) -> FxHashSet<TypeVar> {
        let variables = self.context.type_variables();
        variables.free_in_each(self.context.monomorphic_types())
    }

    fn settle_entry_success(&mut self, members: &[(BindingId, &TypedExpr)], span: Span) {
        let entry = members
            .iter()
            .find(|(binding, _)| self.context.is_entry(*binding));
        if let Some((_, value)) = entry {
            self.context.entry_success().settle(&value.ty, span);
        }
    }
}
