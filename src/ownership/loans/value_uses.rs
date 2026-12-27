use super::never_returning_calls::NeverReturningCalls;
use super::value_target::ValueTarget;
use crate::core::{BindingId, OperandUse};
use crate::types::TypedProgram;

pub struct ValueUses<'p> {
    program: &'p TypedProgram,
}

impl<'p> ValueUses<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn by(&self, target: ValueTarget<'_>) -> OperandUse {
        match target {
            ValueTarget::Operand(callee, position) => (self.program.template_borrows)
                .read_registered(callee, OperandUse::Taken, |template| {
                    template.operand_use(position)
                }),
            ValueTarget::Binder(binding) if self.is_wildcard(binding) => OperandUse::Untouched,
            ValueTarget::Binder(_) | ValueTarget::Callee | ValueTarget::Value => OperandUse::Taken,
        }
    }

    pub fn never_returning_calls(&self) -> NeverReturningCalls<'p> {
        NeverReturningCalls::new(self.program)
    }

    fn is_wildcard(&self, binding: BindingId) -> bool {
        self.program.bindings.get(binding).is_wildcard()
    }
}
