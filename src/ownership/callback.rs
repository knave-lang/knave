use super::received::Received;
use crate::types::{TypedArgument, TypedExprKind, TypedLambda};

pub(super) struct Callback<'e> {
    lambda: &'e TypedLambda,
    received: Received,
}

impl<'e> Callback<'e> {
    pub(super) fn passed(argument: &'e TypedArgument, received: Received) -> Option<Self> {
        match &argument.value.kind {
            TypedExprKind::Fn(lambda) => Some(Self { lambda, received }),
            _ => None,
        }
    }

    pub(super) fn lambda(&self) -> &'e TypedLambda {
        self.lambda
    }

    pub(super) fn received(&self) -> Received {
        self.received
    }
}
