use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::expand::{MacroRun, MacroRuntime};
use crate::interpret::Value;

pub struct MacroInterpreter;

impl MacroRuntime for MacroInterpreter {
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
