use crate::requests::{ExpressionLowering, Handled, ScopeChange};
use crate::state::reports::TypeNoteScope;
use crate::syntax::{Diagnostic, Expr, Form};

pub struct WhereType<'f> {
    condition: &'f Form,
}

impl<'f> WhereType<'f> {
    pub fn new(condition: &'f Form) -> Self {
        Self { condition }
    }

    pub fn lower<C>(self, context: &mut C) -> Result<Expr, Diagnostic>
    where
        TypeNoteScope: ScopeChange<C>,
        for<'a> ExpressionLowering<'a>: Handled<C>,
    {
        let hidden = TypeNoteScope { shown: false };
        hidden.within(context, |context| {
            ExpressionLowering(self.condition).handle(context)
        })
    }
}
