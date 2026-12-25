use knave::source::SourceMap;
use knave::types::{CaptureMode, TypedExpr, TypedExprKind, TypedProgram};

pub struct CaptureModeReport<'p> {
    program: &'p TypedProgram,
    sources: &'p SourceMap,
}

impl<'p> CaptureModeReport<'p> {
    pub fn new(program: &'p TypedProgram, sources: &'p SourceMap) -> Self {
        Self { program, sources }
    }

    pub fn text(&self) -> String {
        self.program
            .entry_module()
            .definitions
            .iter()
            .flat_map(|definition| definition.value.children())
            .map(|expr| self.of_expression(expr))
            .collect()
    }

    fn of_expression(&self, expr: &TypedExpr) -> String {
        let children = expr.children().into_iter();
        self.line(expr).unwrap_or_default()
            + &children
                .map(|child| self.of_expression(child))
                .collect::<String>()
    }

    fn line(&self, expr: &TypedExpr) -> Option<String> {
        let TypedExprKind::Fn(lambda) = &expr.kind else {
            return None;
        };
        let position = self.sources.locations().start_of(expr.span);
        let mode = match lambda.facts.capture_mode {
            CaptureMode::ByMove => "captures by move",
            CaptureMode::ByUse => "captures by use",
        };
        Some(format!("{position} closure: {mode}\n"))
    }
}
