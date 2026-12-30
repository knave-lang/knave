use crate::types::{PassedCall, TypedArgument, TypedExprKind, TypedLambda};

pub(in crate::ownership) struct ImmediateCall<'e> {
    pub passed: PassedCall<'e>,
    pub lambda: &'e TypedLambda,
}

impl<'e> ImmediateCall<'e> {
    pub(in crate::ownership) fn of(passed: &PassedCall<'e>) -> Option<Self> {
        Some(Self {
            passed: *passed,
            lambda: passed.immediate_lambda()?,
        })
    }

    pub(super) fn closures_and_later_first_values(
        &self,
    ) -> impl Iterator<Item = (&'e TypedLambda, &'e [TypedArgument])> + use<'e> {
        let first_values = self.passed.arguments;
        (first_values.iter().enumerate()).filter_map(|(position, first_value)| {
            match &first_value.value.kind {
                TypedExprKind::Fn(closure) => Some((&**closure, &first_values[position + 1..])),
                _ => None,
            }
        })
    }
}
