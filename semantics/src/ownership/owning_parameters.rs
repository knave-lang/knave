use super::functions::FunctionTable;
use super::inferred_modes::InferredModes;
use super::named_callee::NamedCallee;
use super::ownership_cause::OwnershipCause;
use super::owning_parameter::OwningParameter;
use super::written_functions::WrittenFunctions;
use crate::core::BindingId;
use crate::types::{TailCalls, TypedExpr, TypedProgram};

pub struct OwningParameters<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    inferred: &'p InferredModes,
}

impl<'p> OwningParameters<'p> {
    pub fn new(
        program: &'p TypedProgram,
        functions: &'p FunctionTable,
        inferred: &'p InferredModes,
    ) -> Self {
        Self {
            program,
            functions,
            inferred,
        }
    }

    pub fn of_callee(&self, callee: &TypedExpr, position: usize) -> Option<OwningParameter<'p>> {
        self.of_function(NamedCallee::of(callee)?, position)
    }

    pub fn of_function(&self, function: BindingId, position: usize) -> Option<OwningParameter<'p>> {
        let function_name = WrittenFunctions::new(self.program).name(function)?;
        let info = self.functions.get(function)?;
        let slot = info.params.get(position)?;
        let cause = if slot.inferable {
            self.inferred_cause(function, slot.binding)?
        } else {
            OwnershipCause::Declaration(info.lambda.params[position].span)
        };
        Some(OwningParameter {
            binding: slot.binding,
            function: function_name,
            parameter: self.program.bindings.get(slot.binding).name(),
            cause,
        })
    }

    fn inferred_cause(&self, function: BindingId, parameter: BindingId) -> Option<OwnershipCause> {
        self.inferred
            .first_owning_use(parameter)
            .map(OwnershipCause::Use)
            .or_else(|| self.new_value(function, parameter))
    }

    fn new_value(&self, function: BindingId, parameter: BindingId) -> Option<OwnershipCause> {
        let lambda = &self.functions.get(function)?.lambda;
        TailCalls::of(Some(function), lambda)
            .new_values(lambda)
            .find(|(rebuilt, _)| *rebuilt == parameter)
            .map(|(_, value)| OwnershipCause::NewValue(value))
    }
}
