use rustc_hash::FxHashSet;

use super::passed_argument::PassedArgument;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct TiedCall<'e> {
    pub closure: &'e TypedLambda,
    pub lent: Vec<PassedArgument<'e>>,
}

impl<'e> TiedCall<'e> {
    pub(super) fn in_value(
        value: &'e TypedExpr,
        aliases: &LetAliases<'e>,
        tied: &FxHashSet<BindingId>,
    ) -> Option<Self> {
        PassedCall::of(value).and_then(|call| Self::of(call, aliases, tied))
    }

    pub(super) fn of(
        call: PassedCall<'e>,
        aliases: &LetAliases<'e>,
        tied: &FxHashSet<BindingId>,
    ) -> Option<Self> {
        let TypedExprKind::Fn(closure) = &aliases.resolve(call.callee).kind else {
            return None;
        };
        let lent: Vec<PassedArgument> = (closure.params.iter().zip(call.arguments))
            .filter(|(parameter, _)| tied.contains(&parameter.binding))
            .map(|(parameter, argument)| PassedArgument::bound_to(parameter, argument))
            .collect();
        (!lent.is_empty()).then_some(Self { closure, lent })
    }
}
