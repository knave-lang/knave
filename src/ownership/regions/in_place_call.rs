use crate::core::BindingId;
use crate::types::{TailCalls, TypedArgument, TypedExpr, TypedLambda};

pub(super) struct InPlaceCall<'e> {
    lambda: &'e TypedLambda,
    arguments: &'e [TypedArgument],
}

impl<'e> InPlaceCall<'e> {
    pub(super) fn new(lambda: &'e TypedLambda, arguments: &'e [TypedArgument]) -> Self {
        Self { lambda, arguments }
    }

    pub(super) fn first_values(&self) -> Vec<(BindingId, &'e TypedExpr)> {
        Self::received(self.lambda, self.arguments).collect()
    }

    pub(super) fn next_values(&self) -> Vec<(BindingId, &'e TypedExpr)> {
        Self::values_of_each_recur(self.lambda)
    }

    pub(super) fn values_of_each_recur(lambda: &'e TypedLambda) -> Vec<(BindingId, &'e TypedExpr)> {
        (TailCalls::of(None, lambda).arguments().iter())
            .flat_map(|values| Self::received(lambda, values))
            .collect()
    }

    fn received(
        lambda: &'e TypedLambda,
        values: &'e [TypedArgument],
    ) -> impl Iterator<Item = (BindingId, &'e TypedExpr)> {
        (lambda.params.iter().zip(values))
            .map(|(parameter, argument)| (parameter.binding, &argument.value))
    }
}
