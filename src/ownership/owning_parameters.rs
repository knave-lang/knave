use rustc_hash::FxHashMap;

use super::functions::{FunctionTable, ParamMode};
use super::modes::ModeInference;
use super::tail_calls::TailCalls;
use super::written_functions::WrittenFunctions;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{CopyRules, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct OwningParameter<'p> {
    pub function: &'p str,
    pub parameter: &'p str,
    pub cause: OwnershipCause,
}

pub enum OwnershipCause {
    Use(Span),
    Declaration(Span),
    NewValue(Span),
}

pub struct OwningParameters<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    modes: &'p FxHashMap<BindingId, ParamMode>,
}

impl<'p> OwningParameters<'p> {
    pub fn new(
        program: &'p TypedProgram,
        functions: &'p FunctionTable,
        modes: &'p FxHashMap<BindingId, ParamMode>,
    ) -> Self {
        Self {
            program,
            functions,
            modes,
        }
    }

    pub fn of_callee(&self, callee: &TypedExpr, position: usize) -> Option<OwningParameter<'p>> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function) | TypedLeaf::Local(function)) => {
                self.of_function(function, position)
            }
            _ => None,
        }
    }

    pub fn of_function(&self, function: BindingId, position: usize) -> Option<OwningParameter<'p>> {
        let function_name = WrittenFunctions::new(&self.program.bindings).name(function)?;
        let info = self.functions.get(function)?;
        let slot = info.params.get(position)?;
        let cause = if slot.inferable {
            self.inferred_cause(function, slot.binding)?
        } else {
            OwnershipCause::Declaration(info.lambda.params[position].span)
        };
        Some(OwningParameter {
            function: function_name,
            parameter: self.program.bindings.get(slot.binding).name(),
            cause,
        })
    }

    fn inferred_cause(&self, function: BindingId, parameter: BindingId) -> Option<OwnershipCause> {
        let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
        ModeInference::new(self.functions, copy)
            .owning_use(function, parameter, self.modes)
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
