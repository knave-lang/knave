use super::{MacroRun, MacroRuntime};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::interpret::Value;

pub struct FixtureRuntime;

impl MacroRuntime for FixtureRuntime {
    fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic> {
        run.into_interpreter().evaluate(expr)
    }

    fn call(
        &self,
        callee: &Value,
        arguments: Vec<Value>,
        run: MacroRun<'_>,
    ) -> Result<Value, Diagnostic> {
        let call_site = run.call_site();
        run.into_interpreter().call(callee, arguments, call_site)
    }
}
