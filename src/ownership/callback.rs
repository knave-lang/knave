use crate::types::{ClosureKind, TypedArgument, TypedExprKind, TypedLambda};

pub(super) struct Callback<'e> {
    lambda: &'e TypedLambda,
    demanded: ClosureKind,
}

impl<'e> Callback<'e> {
    pub(super) fn passed_as(
        argument: &'e TypedArgument,
        called_as: Option<ClosureKind>,
    ) -> Option<Self> {
        let demanded = called_as.filter(|kind| *kind != ClosureKind::FnOnce)?;
        match &argument.value.kind {
            TypedExprKind::Fn(lambda) => Some(Self { lambda, demanded }),
            _ => None,
        }
    }

    pub(super) fn lambda(&self) -> &'e TypedLambda {
        self.lambda
    }

    pub(super) fn demanded(&self) -> ClosureKind {
        self.demanded
    }
}
