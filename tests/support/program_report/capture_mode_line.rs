use knave::types::{CaptureMode, TypedExpr, TypedExprKind, TypedProgram};

use super::expression_report::ExpressionLine;

pub struct CaptureModeLine<'p> {
    program: &'p TypedProgram,
}

impl<'p> CaptureModeLine<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    fn is_value_of_a_definition(&self, expr: &TypedExpr) -> bool {
        let mut definitions = self.program.entry_module().definitions.iter();
        definitions.any(|definition| std::ptr::eq(&definition.value, expr))
    }
}

impl ExpressionLine for CaptureModeLine<'_> {
    fn line(&self, expr: &TypedExpr) -> Option<String> {
        let TypedExprKind::Fn(lambda) = &expr.kind else {
            return None;
        };
        if self.is_value_of_a_definition(expr) {
            return None;
        }
        let mode = match lambda.facts.capture_mode {
            CaptureMode::ByMove => "captures by move",
            CaptureMode::ByEnclosingMove => "captures by the move of the closure around it",
            CaptureMode::ByUse => "captures by use",
        };
        Some(format!("closure: {mode}"))
    }
}
