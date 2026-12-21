mod builtin_host;
mod groups;
mod host;
mod host_dispatch;
mod lent;
#[cfg(test)]
mod partial_host;

pub use builtin_host::BuiltinHost;
pub use groups::{ExpansionCallbacks, GlobalValues, Warnings};
pub use host::Host;
pub use host_dispatch::HostDispatch;
pub use lent::{HostGroup, Lent};

use crate::syntax::{Diagnostic, Form};

#[derive(Clone, Debug)]
pub enum MacroCode {
    Return(Form),
    ExpandCall(Form),
    RequireModule(String, Form),
    GlobalValue(String),
    Warn(String, Form),
}

pub struct Interpreter<'h, H: ?Sized> {
    host: &'h mut H,
}

impl<'h, H: ?Sized + HostDispatch> Interpreter<'h, H> {
    pub fn new(host: &'h mut H) -> Self {
        Self { host }
    }

    pub fn run(&mut self, code: &MacroCode) -> Result<Form, Diagnostic> {
        match code {
            MacroCode::Return(form) => Ok(form.clone()),
            MacroCode::GlobalValue(name) => self.host.read_global(name),
            builtin => self.host.run_builtin(builtin),
        }
    }
}
