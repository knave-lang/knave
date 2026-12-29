use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::expand::{MacroRun, MacroRuntime};
use crate::interpret::{Interpreter, Value};

pub struct MacroInterpreter;

impl MacroRuntime for MacroInterpreter {
    fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic> {
        Interpreter::new(run.host, run.call_site, run.steps).evaluate(expr)
    }

    fn call(
        &self,
        callee: &Value,
        arguments: Vec<Value>,
        run: MacroRun<'_>,
    ) -> Result<Value, Diagnostic> {
        Interpreter::new(run.host, run.call_site, run.steps).call(callee, arguments, run.call_site)
    }
}
