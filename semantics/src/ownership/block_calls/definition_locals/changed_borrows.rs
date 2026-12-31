use super::DefinitionLocals;
use crate::types::TypedLambda;

pub struct ChangedBorrows<'l, 'p> {
    locals: &'l DefinitionLocals<'p>,
}

impl<'l, 'p> ChangedBorrows<'l, 'p> {
    pub fn within(locals: &'l DefinitionLocals<'p>) -> Self {
        Self { locals }
    }

    pub fn are_in(&self, closure: &TypedLambda) -> bool {
        (closure.params.iter()).any(|param| {
            self.locals.mutable_bindings().hold_the_value_of(param)
                && self.locals.program.borrow_lifetimes(&param.ty) > 0
        })
    }
}
