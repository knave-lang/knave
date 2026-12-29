use super::function_results::FunctionResults;
use super::matched_function::MatchedFunction;
use crate::ownership::function_value::FunctionParts;
use crate::ownership::function_values::FunctionValues;
use crate::ownership::parameter_adjustments::ParameterAdjustments;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct FunctionMatcher<'a> {
    function_values: FunctionValues<'a>,
    adjustments: ParameterAdjustments<'a>,
    results: FunctionResults<'a>,
}

impl<'a> FunctionMatcher<'a> {
    pub(super) fn new(
        function_values: FunctionValues<'a>,
        adjustments: ParameterAdjustments<'a>,
        results: FunctionResults<'a>,
    ) -> Self {
        Self {
            function_values,
            adjustments,
            results,
        }
    }

    pub(super) fn expected_params(&self, callee: &TypedExpr) -> Option<Vec<Type>> {
        let Type::Function(_, parameters, _) = &callee.ty else {
            return None;
        };
        let used = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.function_values.used_params(*binding, parameters)
            }
            _ => None,
        };
        Some(used.unwrap_or_else(|| parameters.clone()))
    }

    pub(super) fn matched_in_place(
        &self,
        value: &TypedExpr,
        expected: &Type,
    ) -> Option<MatchedFunction> {
        let function = self.function_values.recognize(value)?;
        if self.results.may_hold_the_text_of(function.parts()) {
            MatchedFunction::of_owned_views(function, expected, &self.adjustments)
        } else {
            MatchedFunction::of(function, expected, &self.adjustments)
        }
    }

    pub(super) fn may_return_its_parameter(&self, parts: &FunctionParts) -> bool {
        self.results.may_hold_a_parameter_of(parts)
    }

    pub(super) fn matched_alone(&self, value: &TypedExpr) -> Option<MatchedFunction> {
        let function = self.function_values.recognize(value)?;
        MatchedFunction::of(
            function.without_written_lifetimes(),
            &value.ty.without_written_lifetimes(),
            &self.adjustments,
        )
    }
}
