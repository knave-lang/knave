use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};

pub(in crate::types::forms) struct PassedQuery<'c> {
    argument: &'c TypedArgument,
}

impl<'c> PassedQuery<'c> {
    const POSITION: usize = 1;

    pub(in crate::types::forms) fn of(call: &'c TypedExpr) -> Self {
        let passed = PassedCall::of(call).expect("a map lookup types as a call");
        Self::new(&passed.arguments[Self::POSITION])
    }

    pub(in crate::types::forms) fn new(argument: &'c TypedArgument) -> Self {
        Self { argument }
    }

    pub(in crate::types::forms) fn type_for(&self, parameter: Type) -> Type {
        match self.argument.borrow {
            Borrow::Shared => self.argument.value.ty.clone(),
            _ => parameter,
        }
    }
}
