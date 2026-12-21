use super::{BuiltinHost, ExpansionCallbacks, GlobalValues, Host, Lent, MacroCode, Warnings};
use crate::syntax::{Diagnostic, Form};

pub trait HostDispatch {
    fn run_builtin(&mut self, code: &MacroCode) -> Result<Form, Diagnostic>;
    fn read_global(&mut self, name: &str) -> Result<Form, Diagnostic>;
}

impl<H> HostDispatch for H
where
    H: Host,
    dyn GlobalValues: Lent<H>,
    dyn ExpansionCallbacks: Lent<H>,
    dyn Warnings: Lent<H>,
{
    fn run_builtin(&mut self, code: &MacroCode) -> Result<Form, Diagnostic> {
        match code {
            MacroCode::ExpandCall(call) => {
                BuiltinHost::new(self, "expand-call")
                    .granted::<dyn ExpansionCallbacks, _>(|callbacks| callbacks.expand_call(call))?
            }
            MacroCode::RequireModule(module, then) => {
                BuiltinHost::new(self, "require-module").granted::<dyn ExpansionCallbacks, _>(
                    |callbacks| callbacks.require_module(module),
                )??;
                Ok(then.clone())
            }
            MacroCode::Warn(text, then) => {
                let warning = Diagnostic(text.clone());
                BuiltinHost::new(self, "warn")
                    .granted::<dyn Warnings, _>(|warnings| warnings.report_warning(warning))?;
                Ok(then.clone())
            }
            MacroCode::Return(form) => Ok(form.clone()),
            MacroCode::GlobalValue(name) => self.read_global(name),
        }
    }

    fn read_global(&mut self, name: &str) -> Result<Form, Diagnostic> {
        self.lend::<dyn GlobalValues, _>(|globals| globals.global_value(name))
            .ok_or_else(|| Diagnostic("the host offers no global values".to_string()))?
    }
}
