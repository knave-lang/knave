use std::cell::RefCell;
use std::rc::Rc;

use crate::core::{BindingId, BindingKind, Expr, ExprKind, Item, ItemKind, Lambda};
use crate::diagnostic::Diagnostic;
use crate::expand::{MacroRun, MacroRuntime, Program};
use crate::interpret::{Closure, Value};
use crate::run::MacroInterpreter;

#[derive(Default)]
pub(super) struct MacroRecorder {
    macros: RefCell<Vec<(BindingId, Rc<Lambda>)>>,
}

impl MacroRecorder {
    pub(super) fn define_macros_in(self, program: &mut Program) {
        for (binding, lambda) in self.macros.into_inner() {
            let written = program.bindings.get(binding);
            let kind = written.kind();
            let span = written.span().expect("a macro is written in a source");
            let value = Expr::new(ExprKind::Fn(lambda), span);
            let module = (program.modules.iter_mut())
                .find(|module| kind == BindingKind::Macro(module.id))
                .expect("a compiled macro's module is expanded");
            module.items.push(Item {
                kind: ItemKind::Def(binding, Rc::new(value)),
                span,
                hidden: false,
            });
        }
    }
}

impl MacroRuntime for MacroRecorder {
    fn evaluate(&self, expr: &Expr, run: MacroRun<'_>) -> Result<Value, Diagnostic> {
        MacroInterpreter.evaluate(expr, run)
    }

    fn call(
        &self,
        callee: &Value,
        arguments: Vec<Value>,
        run: MacroRun<'_>,
    ) -> Result<Value, Diagnostic> {
        MacroInterpreter.call(callee, arguments, run)
    }

    fn observe_macros(&self, macros: &mut dyn Iterator<Item = (BindingId, &Closure)>) {
        let mut observed: Vec<_> = macros
            .map(|(binding, closure)| (binding, Rc::clone(&closure.lambda)))
            .collect();
        observed.sort_by_key(|(binding, _)| *binding);
        self.macros.replace(observed);
    }
}
