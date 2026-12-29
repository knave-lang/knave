use crate::types::{
    Borrow, Lifetime, PassedCall, Type, TypedArgument, TypedBinder, TypedLambda, TypedProgram,
};

pub struct SharedContent<'p> {
    program: &'p TypedProgram,
}

impl<'p> SharedContent<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn positions_in(&self, call: PassedCall<'_>, called: &TypedLambda) -> Vec<usize> {
        if !(call.arguments.iter()).any(Self::may_lend_as_mutable) {
            return Vec::new();
        }
        (called.params.iter().enumerate())
            .filter(|(_, parameter)| self.shares_one_lifetime_with_its_content(parameter))
            .map(|(position, _)| position)
            .collect()
    }

    fn may_lend_as_mutable(argument: &TypedArgument) -> bool {
        matches!(
            argument.borrow,
            Borrow::Mutable | Borrow::Reborrow | Borrow::Passthrough
        )
    }

    fn shares_one_lifetime_with_its_content(&self, parameter: &TypedBinder) -> bool {
        matches!(
            &parameter.ty,
            Type::Mut(Lifetime::Elided, content) if self.program.borrow_lifetimes(content) > 0
        )
    }
}
