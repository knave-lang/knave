use crate::emit::plan::EmitPlan;
use crate::types::{Scheme, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(in crate::emit) struct Signatures<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> Signatures<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(in crate::emit) fn of(&self, callee: &TypedExpr) -> Option<&'a Scheme> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                Some(&self.plan.definition(*function)?.scheme)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.templates.borrows.inline();
                templates.carried_scheme(template)
            }
            _ => None,
        }
    }
}
