use crate::core::OperandUse;
use crate::types::{
    PassedCall, RegisteredTemplate, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CalledTemplates<'p> {
    program: &'p TypedProgram,
}

impl<'p> CalledTemplates<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn never_return_from(&self, expr: &TypedExpr) -> bool {
        match PassedCall::of(expr) {
            Some(call) => self.never_returns(call.callee),
            None => !matches!(expr.ty, Type::Function(..)) && self.never_returns(expr),
        }
    }

    pub fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.program.template_borrows).read_registered(callee, false, |template| {
            template.operand_use(position) == OperandUse::Untouched
                && template.read(false, |text, _| {
                    !text.placeholders().any(|written| written == position)
                })
        }) && !self.has_clauses(callee)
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
