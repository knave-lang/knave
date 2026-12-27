use knave::source::SourceMap;
use knave::types::{TypedExpr, TypedProgram};

pub trait ExpressionLine {
    fn line(&self, expr: &TypedExpr) -> Option<String>;
}

pub struct ExpressionReport<'p, Line> {
    program: &'p TypedProgram,
    sources: &'p SourceMap,
    line: Line,
}

impl<'p, Line: ExpressionLine> ExpressionReport<'p, Line> {
    pub fn new(program: &'p TypedProgram, sources: &'p SourceMap, line: Line) -> Self {
        Self {
            program,
            sources,
            line,
        }
    }

    pub fn text(&self) -> String {
        let definitions = self.program.entry_module().definitions.iter();
        definitions
            .map(|definition| self.of_expression(&definition.value))
            .collect()
    }

    fn of_expression(&self, expr: &TypedExpr) -> String {
        let children = expr.children().into_iter();
        self.placed_line(expr).unwrap_or_default()
            + &children
                .map(|child| self.of_expression(child))
                .collect::<String>()
    }

    fn placed_line(&self, expr: &TypedExpr) -> Option<String> {
        let line = self.line.line(expr)?;
        let position = self.sources.locations().start_of(expr.span);
        Some(format!("{position} {line}\n"))
    }
}
