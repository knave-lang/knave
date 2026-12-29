use super::function_results::FunctionResults;
use super::matched_function::MatchedFunction;
use super::value_place::ValuePlace;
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

    pub(super) fn matched_in(
        &self,
        place: &ValuePlace,
        value: &TypedExpr,
        expected: &Type,
    ) -> Option<MatchedFunction> {
        let function = self.function_values.recognize(value)?;
        if self.lends_views_in(place, function.parts()) {
            MatchedFunction::of(function, expected, &self.adjustments)
        } else {
            MatchedFunction::of_owned_views(function, expected, &self.adjustments)
        }
    }

    fn lends_views_in(&self, place: &ValuePlace, parts: &FunctionParts) -> bool {
        !self.results.may_hold_the_text_of(parts)
            || (place.keeps_the_function() && self.results.are_writable_for(parts))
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

    pub(super) fn can_write_the_type_of(&self, value: &TypedExpr) -> bool {
        (self.function_values.recognize(value))
            .is_some_and(|function| self.results.are_writable_for(function.parts()))
    }

    pub(super) fn with_lent_views(&self, function: &Type) -> Option<Type> {
        self.adjustments.with_lent_views(function)
    }
}
