use super::literal_context::LiteralContext;
use super::rust_type_rules::RustTypeRules;
use crate::types::stated_types::{SettledCalls, StatedValues};
use crate::types::{TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(in crate::emit) struct TypedValues<'a> {
    parameters: &'a [TypedBinder],
    stated: StatedValues<'a, RustTypeRules<'a>>,
}

impl<'a> TypedValues<'a> {
    pub(in crate::emit) fn in_function(
        function: &'a TypedExpr,
        rules: &'a RustTypeRules<'a>,
        settled_calls: &'a SettledCalls,
    ) -> Self {
        let parameters = match &function.kind {
            TypedExprKind::Fn(function) => function.params.as_slice(),
            _ => &[],
        };
        Self {
            parameters,
            stated: StatedValues::new(rules, settled_calls),
        }
    }

    pub(in crate::emit) fn enter_closure(&self, closure: &TypedLambda) {
        self.stated.enter_closure(closure);
    }

    pub(super) fn include(&self, value: &TypedExpr) -> bool {
        self.include_the_parameter(value) || self.stated.include(value)
    }

    pub(in crate::emit) fn include_each_argument(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        self.stated.include_each_argument(callee, arguments)
    }

    pub(in crate::emit) fn beside(&self, value: &TypedExpr) -> LiteralContext {
        if self.include(value) {
            LiteralContext::Known
        } else {
            LiteralContext::Presumed
        }
    }

    pub(in crate::emit) fn beside_parameter(&self, parameter: &TypedBinder) -> LiteralContext {
        if self.stated.include_parameter(parameter.binding) {
            LiteralContext::Known
        } else {
            LiteralContext::Presumed
        }
    }

    fn include_the_parameter(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = &value.kind else {
            return false;
        };
        (self.parameters.iter()).any(|parameter| parameter.binding == *local)
    }
}
