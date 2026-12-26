use rustc_hash::FxHashSet;

use super::ReturnedBorrows;
use crate::core::BindingId;
use crate::ownership::result_scope::ResultScope;
use crate::types::{TypedExpr, TypedExprKind};

pub struct ReportedLocalBorrows<'p> {
    returned: ReturnedBorrows<'p>,
    escaping_locals: FxHashSet<BindingId>,
}

impl<'p> ReportedLocalBorrows<'p> {
    pub fn new(returned: ReturnedBorrows<'p>, escaping_locals: FxHashSet<BindingId>) -> Self {
        Self {
            returned,
            escaping_locals,
        }
    }

    pub fn include(&self, value: &TypedExpr, scope: ResultScope) -> bool {
        let owner = match &value.kind {
            TypedExprKind::Borrow(_, owner) => owner,
            _ => value,
        };
        self.is_escaping_local(owner) || self.is_returned_from(scope, owner)
    }

    fn is_escaping_local(&self, value: &TypedExpr) -> bool {
        (value.place_root()).is_some_and(|root| self.escaping_locals.contains(&root))
    }

    fn is_returned_from(&self, scope: ResultScope, value: &TypedExpr) -> bool {
        scope
            .returning()
            .and_then(|(lambda, owner)| self.returned.local_borrow(lambda, owner))
            .is_some_and(|borrow| borrow.is_of(value))
    }
}
