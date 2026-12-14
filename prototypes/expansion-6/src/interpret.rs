use crate::syntax::{Diagnostic, Form};

#[derive(Clone, Debug)]
pub enum MacroCode {
    Return(Form),
    ExpandCall(Form),
    RequireModule(String, Form),
    GlobalValue(String),
    Warn(String, Form),
}

pub trait GlobalValues {
    fn global_value(&mut self, name: &str) -> Result<Form, Diagnostic>;
}

pub trait ExpansionCallbacks {
    fn expand_call(&mut self, call: &Form) -> Result<Form, Diagnostic>;
    fn require_module(&mut self, module: &str) -> Result<(), Diagnostic>;
}

pub trait Warnings {
    fn report_warning(&mut self, warning: Diagnostic);
}

pub trait Host {
    fn global_values<T>(&mut self, use_facet: impl FnOnce(&mut dyn GlobalValues) -> T)
    -> Option<T>;
    fn expansion_callbacks<T>(
        &mut self,
        use_facet: impl FnOnce(&mut dyn ExpansionCallbacks) -> T,
    ) -> Option<T>;
    fn warnings<T>(&mut self, use_facet: impl FnOnce(&mut dyn Warnings) -> T) -> Option<T>;
}

pub struct Interpreter<'h, H> {
    host: &'h mut H,
}

impl<'h, H: Host> Interpreter<'h, H> {
    pub fn new(host: &'h mut H) -> Self {
        Self { host }
    }

    pub fn run(&mut self, code: &MacroCode) -> Result<Form, Diagnostic> {
        match code {
            MacroCode::Return(form) => Ok(form.clone()),
            MacroCode::ExpandCall(call) => Self::granted(
                self.host
                    .expansion_callbacks(|callbacks| callbacks.expand_call(call)),
            )?,
            MacroCode::RequireModule(module, then) => {
                Self::granted(
                    self.host
                        .expansion_callbacks(|callbacks| callbacks.require_module(module)),
                )??;
                Ok(then.clone())
            }
            MacroCode::GlobalValue(name) => Self::granted(
                self.host
                    .global_values(|globals| globals.global_value(name)),
            )?,
            MacroCode::Warn(text, then) => {
                let warning = Diagnostic(text.clone());
                Self::granted(
                    self.host
                        .warnings(|warnings| warnings.report_warning(warning)),
                )?;
                Ok(then.clone())
            }
        }
    }

    fn granted<T>(lent: Option<T>) -> Result<T, Diagnostic> {
        lent.ok_or_else(|| Diagnostic("the host refuses this group".to_string()))
    }
}
