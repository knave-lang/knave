use std::rc::Rc;

use super::plan::EmitPlan;
use crate::core::{BindingId, RustTemplate};
use crate::types::{ClauseChoice, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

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
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(Rc::clone(template)),
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.of_definition(*binding, &callee.ty)
            }
            _ => None,
        }
    }

    pub(super) fn of_definition(
        &self,
        binding: BindingId,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let definition = self.plan.definition(binding)?;
        let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &definition.value.kind else {
            return None;
        };
        let clauses = ClauseChoice::new(self.program);
        Some(clauses.for_call(template, definition, instantiated))
    }
}
