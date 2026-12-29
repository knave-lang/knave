use rustc_hash::FxHashSet;

use super::OpenExpressions;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::discharge_context::DischargeContext;
use crate::types::discharge_rechecks::DischargeRechecks;
use crate::types::forms::{TypeUnification, UnknownResolution};
use crate::types::generalization::GeneralizationContext;
use crate::types::generalized_parameters::GeneralizedParameters;
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::obligations::ObligationPass;
use crate::types::ty::TypeVar;
use crate::types::typed::TypedExpr;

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
        let becomes_generic = !vars.is_empty();
        self.context
            .generalization(span)
            .generalize(vars, start, &rules);
        self.discharge_deferring();
        if becomes_generic {
            self.discharge_while_progressing();
        } else {
            self.settle_open_expressions(members);
        }
    }

    fn discharge_while_progressing(&mut self) {
        while self.context.obligations().another_pass_can_progress() {
            self.discharge_deferring();
        }
    }

    fn settle_open_expressions(&mut self, members: &[(BindingId, &TypedExpr)]) {
        while self.context.obligations().another_pass_can_progress() {
            let open = OpenExpressions::new(self.context.type_variables()).variables_in(members);
            ObligationDischarge::new(self.context).discharge_linked(open);
        }
    }

    fn linked_vars(&mut self, members: &[(BindingId, &TypedExpr)], span: Span) -> Vec<TypeVar> {
        let vars = self.settled_vars(members);
        self.context.variable_linking().link(&vars, span);
        if self.context.variable_linking().share_reads(&vars, span) {
            self.discharge_deferring();
            return self.linked_vars(members, span);
        }
        vars
    }

    fn settled_vars(&mut self, members: &[(BindingId, &TypedExpr)]) -> Vec<TypeVar> {
        let mut vars = self.component_vars(members);
        while !vars.is_empty() && self.context.obligations().another_pass_can_progress() {
            self.discharge_deferring();
            vars = self.component_vars(members);
        }
        vars
    }

    fn discharge_deferring(&mut self) {
        ObligationDischarge::new(self.context).discharge_obligations(ObligationPass::Deferring);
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
