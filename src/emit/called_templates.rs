use std::rc::Rc;

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::path_step::PathStep;
use super::plan::EmitPlan;
use crate::core::{BindingId, RustTemplate};
use crate::types::{
    BorrowedIndex, ClauseChoice, RustType, Type, TypedExpr, TypedExprKind, TypedProgram,
};

#[derive(Clone, Copy)]
pub(super) struct CalledTemplates<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> CalledTemplates<'p> {
    pub(super) fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
    }

    pub(super) fn of(&self, callee: &TypedExpr) -> Option<Rc<RustTemplate>> {
        self.with_chosen_clause(CalleeDefinitions::new(self.plan).of(callee), &callee.ty)
    }

    pub(super) fn read_an_item(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Call(callee, _) = &value.kind else {
            return false;
        };
        (self.of(callee)).is_some_and(|template| BorrowedIndex::place(&template.template).is_some())
    }

    pub(super) fn build_a_pair(&self, step: PathStep<'_>) -> bool {
        (step.passed_argument())
            .and_then(|(call, _)| self.of(call.callee))
            .is_some_and(|template| *template.template == *RustType::PAIR_TEMPLATE)
    }

    pub(super) fn of_definition(
        &self,
        binding: BindingId,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let definition = CalleeDefinitions::new(self.plan).of_definition(binding);
        self.with_chosen_clause(definition, instantiated)
    }

    fn with_chosen_clause(
        &self,
        callee: CalleeDefinition<'_>,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let CalleeDefinition::Template { template, binding } = callee else {
            return None;
        };
        let definition = binding.and_then(|binding| self.plan.definition(binding));
        Some(definition.map_or_else(
            || Rc::clone(template),
            |definition| {
                ClauseChoice::new(self.program).for_call(template, definition, instantiated)
            },
        ))
    }
}
