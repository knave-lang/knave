use super::called_templates::CalledTemplates;
use super::loan_place::LoanPlace;
use super::value_target::ValueTarget;
use crate::core::{BindingId, OperandUse};
use crate::ownership::subtree::Subtree;
use crate::types::{
    CalledOperands, PassedCall, ReadUsage, Type, TypedExpr, TypedLambda, TypedProgram,
};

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

    pub fn usage_of(&self, target: ValueTarget<'_>, value: &TypedExpr) -> ReadUsage {
        let is_closure = matches!(value.ty, Type::Function(..));
        if is_closure && Self::reads_a_place(target, value) && self.by(target) != OperandUse::Taken
        {
            ReadUsage::MayMove
        } else {
            ReadUsage::Move
        }
    }

    pub fn unread_in<'l>(&self, closure: &'l TypedLambda) -> Vec<&'l TypedExpr> {
        let bound = (closure.body.let_bindings())
            .map(|(binder, value)| (ValueTarget::Binder(binder.binding), value));
        let passed = (closure.body.expressions())
            .flat_map(Subtree::of)
            .filter_map(PassedCall::of)
            .flat_map(Self::passed_to_each_position);
        (bound.chain(passed))
            .filter(|(target, value)| self.leave_unread(*target, value))
            .map(|(_, value)| value)
            .collect()
    }

    fn passed_to_each_position<'l>(
        call: PassedCall<'l>,
    ) -> impl Iterator<Item = (ValueTarget<'l>, &'l TypedExpr)> {
        let PassedCall { callee, arguments } = call;
        (arguments.iter().enumerate()).map(move |(position, argument)| {
            (ValueTarget::Operand(callee, position), &argument.value)
        })
    }

    pub fn leave_unread(&self, target: ValueTarget<'_>, value: &TypedExpr) -> bool {
        match target {
            _ if Self::reads_a_place(target, value) => self.by(target) <= OperandUse::Untouched,
            ValueTarget::Operand(callee, position) => self.operands().leaves_out(callee, position),
            _ => false,
        }
    }

    fn reads_a_place(target: ValueTarget<'_>, value: &TypedExpr) -> bool {
        let read = match target {
            ValueTarget::Binder(_) => value.let_block_value().unwrap_or(value),
            _ => value,
        };
        LoanPlace::of(read).is_some()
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
