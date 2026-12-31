use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub struct PassedCall<'e> {
    pub callee: &'e TypedExpr,
    pub arguments: &'e [TypedArgument],
}

impl<'e> PassedCall<'e> {
    pub fn of(expr: &'e TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) => Some(Self { callee, arguments }),
            TypedExprKind::Assign(assignment) => Some(Self {
                callee: &assignment.template,
                arguments: &assignment.arguments,
            }),
            _ => None,
        }
    }

    pub fn parameter(self, position: usize) -> Option<&'e Type> {
        self.callee.ty.parameters()?.get(position)
    }

    pub fn passes_a_function(self) -> bool {
        (self.arguments.iter()).any(|passed| passed.value.ty.holds_function())
    }

    pub fn is_written_by_the_compiler(self) -> bool {
        matches!(&self.callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.has_written_type())
    }
}
