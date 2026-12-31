use std::rc::Rc;

use super::plan::{CalleeDefinition, CalleeDefinitions, EmitPlan};
use crate::core::{BindingId, RustTemplate};
use crate::types::{
    ClauseChoice, PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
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

    pub(super) fn called_by(&self, value: &TypedExpr) -> Option<Rc<RustTemplate>> {
        self.of(PassedCall::of(value)?.callee)
    }

    pub(super) fn of_definition(
        &self,
        binding: BindingId,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let definition = CalleeDefinitions::new(self.plan).of_definition(binding);
        self.with_chosen_clause(definition, instantiated)
    }

    pub(super) fn is_inline_with_clauses(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.clauses.is_empty())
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
