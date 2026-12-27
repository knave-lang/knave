use crate::types::{
    PassedCall, RegisteredTemplate, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct NeverReturningCalls<'p> {
    program: &'p TypedProgram,
}

impl<'p> NeverReturningCalls<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn include(&self, expr: &TypedExpr) -> bool {
        match PassedCall::of(expr) {
            Some(call) => self.never_returns(call.callee),
            None => !matches!(expr.ty, Type::Function(..)) && self.never_returns(expr),
        }
    }

    fn never_returns(&self, template: &TypedExpr) -> bool {
        (self.program.template_borrows).read_registered(
            template,
            false,
            RegisteredTemplate::never_returns,
        ) && !self.has_clauses(template)
    }

    fn has_clauses(&self, template: &TypedExpr) -> bool {
        matches!(&template.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
            if self.program.template_clauses.offer_another_text(*binding))
    }
}
