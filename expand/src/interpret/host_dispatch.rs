use super::builtins::{BuiltinCall, BuiltinRows, BuiltinTable};
use super::global_values::GlobalValues;
use super::host::Host;
use super::host_group::Lent;
use super::host_problems::HostProblems;
use super::value::Value;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub trait HostDispatch {
    fn run_builtin(&mut self, call: BuiltinCall<'_>) -> Result<Value, Diagnostic>;
    fn read_global(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic>;
}

impl<H: Host> HostDispatch for H
where
    BuiltinTable<H>: BuiltinRows<H>,
    dyn GlobalValues: Lent<H>,
{
    fn run_builtin(&mut self, call: BuiltinCall<'_>) -> Result<Value, Diagnostic> {
        call.run::<H>(self)
    }

    fn read_global(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic> {
        self.lend::<dyn GlobalValues, _>(|values| values.global_value(binding, span))
            .ok_or_else(|| HostProblems::missing_global_values(span))?
    }
}
