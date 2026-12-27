use super::called_templates::CalledTemplates;
use super::value_target::ValueTarget;
use crate::core::{BindingId, OperandUse};
use crate::types::{CalledOperands, TypedProgram};

pub struct ValueUses<'p> {
    program: &'p TypedProgram,
}

impl<'p> ValueUses<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn by(&self, target: ValueTarget<'_>) -> OperandUse {
        match target {
            ValueTarget::Operand(callee, position) => self.operands().use_of(callee, position),
            ValueTarget::Binder(binding) if self.is_wildcard(binding) => OperandUse::Untouched,
            ValueTarget::Statement => OperandUse::Untouched,
            ValueTarget::Binder(_) | ValueTarget::Callee | ValueTarget::Value => OperandUse::Taken,
        }
    }

    pub fn operands(&self) -> CalledOperands<'p> {
        CalledOperands::new(&self.program.template_borrows)
    }

    pub fn called_templates(&self) -> CalledTemplates<'p> {
        CalledTemplates::new(self.program)
    }

    fn is_wildcard(&self, binding: BindingId) -> bool {
        self.program.bindings.get(binding).is_wildcard()
    }
}
