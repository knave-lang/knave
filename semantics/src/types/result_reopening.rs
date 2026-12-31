use super::ty::Type;
use super::unifier::{DefaultedResult, LiteralDemand, LiteralKind, VariableTable};
use crate::core::BindingId;

pub(super) struct ResultReopening<'v> {
    variables: &'v mut VariableTable,
}

impl<'v> ResultReopening<'v> {
    pub(super) fn new(variables: &'v mut VariableTable) -> Self {
        Self { variables }
    }

    pub(super) fn reopen(&mut self, function_type: Type, function: BindingId) -> Type {
        let Type::Function(kind, parameters, mut result) = function_type else {
            return function_type;
        };
        if let Some(reopened) = self.reopened(&result, function) {
            *result = reopened;
        }
        Type::Function(kind, parameters, result)
    }

    fn reopened(&mut self, result: &Type, function: BindingId) -> Option<Type> {
        let Type::Primitive(default) = *result else {
            return None;
        };
        LiteralKind::defaulting_to(default)?;
        let result = DefaultedResult { function, default };
        Some(self.variables.fresh_literal(LiteralDemand::Result(result)))
    }
}
