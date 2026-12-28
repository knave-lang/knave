use super::copied_parts::CopiedParts;
use crate::emit::owner_rules::OwnerRules;
use crate::types::{LentPlaces, PassedCall, TypedExpr, TypedExprKind, TypedLambda};

#[derive(Clone, Copy)]
pub struct RereadBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> RereadBorrow<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_within(self, form: &TypedExpr) -> bool {
        self.is_written_as(form) || (form.children().into_iter()).any(|part| self.is_within(part))
    }

    pub fn is_passed_by(self, form: &TypedExpr) -> bool {
        PassedCall::of(form).is_some_and(|call| {
            TypedLambda::inlinable_literal(call.callee).is_some()
                && (call.arguments.iter()).any(|argument| self.is_within(&argument.value))
        })
    }

    fn is_written_as(self, form: &TypedExpr) -> bool {
        matches!(&form.kind, TypedExprKind::Borrow(_, field) if self.is_a_lent_plain_field(field))
    }

    fn is_a_lent_plain_field(self, field: &TypedExpr) -> bool {
        LentPlaces::new(self.rules.program()).lends_read(field)
            && CopiedParts::new(self.rules).plain_type(field).is_some()
    }
}
