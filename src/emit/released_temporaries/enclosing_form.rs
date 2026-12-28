use super::drop_effect::DropEffect;
use crate::emit::followed_borrows::PlaceUse;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct EnclosingForm<'r, 'p, 'f> {
    rules: &'r OwnerRules<'p>,
    path: &'f [&'f TypedExpr],
    position: usize,
}

impl<'r, 'p, 'f> EnclosingForm<'r, 'p, 'f> {
    pub fn where_a_borrow_ends(
        rules: &'r OwnerRules<'p>,
        path: &'f [&'f TypedExpr],
        end: usize,
    ) -> Self {
        Self {
            rules,
            path,
            position: Self::with_the_reader_of_a_reference(path, end),
        }
    }

    pub fn position(self) -> usize {
        self.position
    }

    pub fn can_hold_the_owner(self) -> bool {
        let has_a_drop_effect = (self.path.last())
            .is_some_and(|temporary| !DropEffect::new(self.rules).is_absent_from(temporary));
        has_a_drop_effect
            && !self.is_a_borrowed_place()
            && !self.loses_the_temporary_behind_a_local()
    }

    fn with_the_reader_of_a_reference(path: &[&TypedExpr], form: usize) -> usize {
        let gives_a_reference = path[form].ty.is_reference()
            && matches!(
                path[form].kind,
                TypedExprKind::Struct(TypedStructExpr::Field(..))
            );
        match form.checked_sub(1) {
            Some(outside) if gives_a_reference && Self::is_a_plain_call(path[outside]) => outside,
            _ => form,
        }
    }

    fn is_a_plain_call(expr: &TypedExpr) -> bool {
        PassedCall::of(expr)
            .is_some_and(|call| TypedLambda::inlinable_literal(call.callee).is_none())
    }

    fn is_a_borrowed_place(self) -> bool {
        PlaceUse::within(&self.path[..self.position]).lends(self.path[self.position])
    }

    fn loses_the_temporary_behind_a_local(self) -> bool {
        let inside = &self.path[self.position + 1..];
        (inside.last()).is_some_and(|temporary| self.rules.drops_plainly(&temporary.ty))
            && (inside.windows(2)).any(|step| PathStep::first_of(step).binds_a_local())
    }
}
