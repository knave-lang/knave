use super::DefinitionLocals;
use crate::ownership::subtree::Subtree;
use crate::types::{TypedExpr, TypedLambda};

pub struct ChangedBorrows<'l, 'p> {
    locals: &'l DefinitionLocals<'p>,
}

impl<'l, 'p> ChangedBorrows<'l, 'p> {
    pub fn within(locals: &'l DefinitionLocals<'p>) -> Self {
        Self { locals }
    }

    pub fn are_in(&self, closure: &TypedLambda) -> bool {
        let bound_in_the_body = (closure.body.expressions())
            .flat_map(Subtree::of)
            .flat_map(TypedExpr::binders);
        (closure.params.iter().chain(bound_in_the_body)).any(|binder| {
            self.locals.mutable_bindings().hold_the_value_of(binder)
                && self.locals.program.borrow_lifetimes(&binder.ty) > 0
        })
    }
}
