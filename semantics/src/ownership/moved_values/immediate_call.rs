use crate::types::{PassedCall, TypedExprKind, TypedLambda};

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

    pub(super) fn closure_first_values(&self) -> impl Iterator<Item = &'e TypedLambda> + use<'e> {
        (self.passed.arguments.iter()).filter_map(|first_value| match &first_value.value.kind {
            TypedExprKind::Fn(closure) => Some(&**closure),
            _ => None,
        })
    }
}
