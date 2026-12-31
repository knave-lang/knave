use super::{MacroRun, MacroRuntime};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::interpret::Value;

pub struct FixtureRuntime;

impl MacroRuntime for FixtureRuntime {
    fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic> {
        run.evaluate(expr)
    }

    fn call(
        &self,
        callee: &Value,
        arguments: Vec<Value>,
        run: MacroRun<'_>,
    ) -> Result<Value, Diagnostic> {
        run.call(callee, arguments)
    }
}
