use crate::types::{ClosureKind, TypedArgument, TypedExprKind, TypedLambda};

pub(super) struct Callback<'e> {
    lambda: &'e TypedLambda,
    demanded: ClosureKind,
}

impl<'e> Callback<'e> {
    pub(super) fn passed_as(argument: &'e TypedArgument, demanded: ClosureKind) -> Option<Self> {
        match &argument.value.kind {
            TypedExprKind::Fn(lambda) if demanded != ClosureKind::FnOnce => {
                Some(Self { lambda, demanded })
            }
            _ => None,
        }
    }

    pub(super) fn lambda(&self) -> &'e TypedLambda {
        self.lambda
    }

    pub(super) fn demanded(&self) -> ClosureKind {
        self.demanded
    }

    pub(super) fn runs_as(&self) -> ClosureKind {
        self.lambda.kind.min(self.demanded)
    }
}
