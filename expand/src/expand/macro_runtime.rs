use crate::core::{BindingId, Expr};
use crate::diagnostic::Diagnostic;
use crate::interpret::{Closure, Host, Interpreter, StepBudget, Value};
use crate::source::Span;

pub trait MacroRuntime {
    fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic>;

    fn call(
        &self,
        callee: &Value,
        arguments: Vec<Value>,
        run: MacroRun<'_>,
    ) -> Result<Value, Diagnostic>;

    fn observe_macros(&self, _macros: &mut dyn Iterator<Item = (BindingId, &Closure)>) {}
}

pub struct MacroRun<'h> {
    host: &'h mut dyn Host,
    call_site: Span,
    steps: StepBudget,
}

impl<'h> MacroRun<'h> {
    pub fn new(host: &'h mut dyn Host, call_site: Span, steps: StepBudget) -> Self {
        Self {
            host,
            call_site,
            steps,
        }
    }

    pub fn evaluate(self, expr: &Expr) -> Result<Value, Diagnostic> {
        self.into_interpreter().evaluate(expr)
    }

    #[inline]
    pub fn call(self, callee: &Value, arguments: Vec<Value>) -> Result<Value, Diagnostic> {
        let call_site = self.call_site;
        self.into_interpreter().call(callee, arguments, call_site)
    }

    fn into_interpreter(self) -> Interpreter<'h> {
        Interpreter::new(self.host, self.call_site, self.steps)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{MacroRun, MacroRuntime};
    use crate::core::{Expr, ModulePath};
    use crate::diagnostic::Diagnostic;
    use crate::expand::expanded_module::ExpandedModule;
    use crate::expand::{Expander, FixtureRuntime};
    use crate::interpret::Value;
    use crate::source::SourceMap;

    #[derive(Default)]
    struct CountingRuntime {
        evaluations: Cell<usize>,
        calls: Cell<usize>,
    }

    impl CountingRuntime {
        fn that_expanded(text: &str) -> Self {
            let runtime = Self::default();
            let mut sources = SourceMap::default();
            let entry = sources.add(ExpandedModule::MODULE, text);
            let expanded = Expander::new(&mut sources, ExpandedModule::module_sources(), &runtime)
                .with_prelude(ExpandedModule::saved_prelude())
                .expand(ModulePath::new(ExpandedModule::MODULE), entry);
            assert!(expanded.is_ok(), "the module expands");
            runtime
        }
    }

    impl MacroRuntime for CountingRuntime {
        fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic> {
            self.evaluations.set(self.evaluations.get() + 1);
            FixtureRuntime.evaluate(expr, run)
        }

        fn call(
            &self,
            callee: &Value,
            arguments: Vec<Value>,
            run: MacroRun<'_>,
        ) -> Result<Value, Diagnostic> {
            self.calls.set(self.calls.get() + 1);
            FixtureRuntime.call(callee, arguments, run)
        }
    }

    #[test]
    fn a_macro_call_runs_in_the_runtime() {
        let uncalled = CountingRuntime::that_expanded("(defmacro pick (form) form)\n(def one 1)");
        let called =
            CountingRuntime::that_expanded("(defmacro pick (form) form)\n(def one (pick 1))");
        assert_eq!(called.calls.get(), uncalled.calls.get() + 1);
    }

    #[test]
    fn a_global_that_a_macro_reads_is_evaluated_in_the_runtime_once() {
        let runtime = CountingRuntime::that_expanded(
            "(def helper (fn (form) form))\n(defmacro pick (form) (helper form))\n\
             (def one (pick 1))\n(def two (pick 2))",
        );
        assert_eq!(runtime.evaluations.get(), 1);
    }
}
