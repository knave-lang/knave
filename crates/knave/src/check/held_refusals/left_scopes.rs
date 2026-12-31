use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;
use crate::types::{ProgramDefinitions, Type, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct LeftScopes<'r> {
    borrowed: Span,
    dropped: Span,
    program: &'r TypedProgram,
}

impl<'r> LeftScopes<'r> {
    pub(super) fn of(borrow: &Diagnostic, program: &'r TypedProgram) -> Self {
        let borrowed = borrow.primary().span();
        Self {
            borrowed,
            dropped: borrow.labels().nth(1).map_or(borrowed, Label::span),
            program,
        }
    }

    pub(super) fn values(&self) -> ValueTypes {
        let values = (ProgramDefinitions::new(self.program).iter())
            .flat_map(|definition| self.values_left_in(&definition.value))
            .collect();
        ValueTypes::of_scopes(values)
    }

    fn values_left_in(&self, expr: &TypedExpr) -> Vec<Type> {
        let nested = self.values_left_inside(expr);
        match (&expr.kind, &expr.ty) {
            (TypedExprKind::Fn(_), Type::Function(_, _, result))
                if nested.is_empty() && self.is_a_left_function(expr) =>
            {
                let mut values = self.values_of_blocks_inside(expr);
                values.push(result.as_ref().clone());
                values
            }
            _ => nested,
        }
    }

    fn values_left_inside(&self, expr: &TypedExpr) -> Vec<Type> {
        (expr.children().into_iter())
            .flat_map(|child| self.values_left_in(child))
            .collect()
    }

    fn values_of_blocks_inside(&self, expr: &TypedExpr) -> Vec<Type> {
        let mut values = Vec::new();
        for child in expr.children() {
            if self.is_a_left_block(child) {
                values.push(child.ty.clone());
            }
            values.extend(self.values_of_blocks_inside(child));
        }
        values
    }

    fn is_a_left_block(&self, expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Control(_)) && expr.span.contains(self.dropped)
    }

    fn is_a_left_function(&self, function: &TypedExpr) -> bool {
        function.span.contains(self.borrowed) && function.span.contains(self.dropped)
    }
}
