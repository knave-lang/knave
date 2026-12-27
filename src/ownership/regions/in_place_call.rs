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
        self.received(self.arguments).collect()
    }

    pub(super) fn next_values(&self) -> Vec<(BindingId, &'e TypedExpr)> {
        (TailCalls::of(None, self.lambda).arguments().into_iter())
            .flat_map(|values| self.received(values))
            .collect()
    }

    fn received(
        &self,
        values: &'e [TypedArgument],
    ) -> impl Iterator<Item = (BindingId, &'e TypedExpr)> + use<'e> {
        (self.lambda.params.iter().zip(values))
            .map(|(parameter, argument)| (parameter.binding, &argument.value))
    }
}
