mod borrowing_types;
mod nameless_values;
mod plain_values;
mod taken_arguments;
mod text_temporaries;
mod visible_drops;

use borrowing_types::BorrowingTypes;
use text_temporaries::TextTemporaries;
use visible_drops::VisibleDrops;

use super::given_function::GivenFunction;
use crate::types::{PassedCall, Type, TypedExprKind, TypedProgram};

pub(super) struct LendingArguments<'a> {
    program: &'a TypedProgram,
    call: PassedCall<'a>,
    borrowing: BorrowingTypes<'a>,
}

impl<'a> LendingArguments<'a> {
    pub(super) fn new(program: &'a TypedProgram, call: PassedCall<'a>) -> Self {
        Self {
            program,
            call,
            borrowing: BorrowingTypes::new(program),
        }
    }

    pub(super) fn need_a_match(&self, conflicting: &[usize], movable: &[usize]) -> bool {
        self.any(conflicting, |ty| self.borrowing.hide_a_borrow_in(ty))
            || self.result_may_lend() && self.any(movable, |ty| self.borrowing.may_include(ty))
            || self.any_holds_a_visible_drop(movable)
            || self.any_borrows_from_its_own_text(movable)
    }

    fn any_holds_a_visible_drop(&self, positions: &[usize]) -> bool {
        let drops = VisibleDrops::new(self.program);
        (positions.iter()).any(|position| drops.occur_in_argument(self.call, *position))
    }

    fn any_borrows_from_its_own_text(&self, positions: &[usize]) -> bool {
        let texts = TextTemporaries::new(self.program);
        (positions.iter())
            .any(|position| texts.may_be_borrowed_by(&self.call.arguments[*position].value))
    }

    fn any(&self, positions: &[usize], holds: impl Fn(&Type) -> bool) -> bool {
        let parameters = self.call.callee.ty.parameters().unwrap_or_default();
        (positions.iter())
            .filter(|position| self.is_computed(**position))
            .any(|position| holds(&parameters[*position]))
    }

    fn is_computed(&self, position: usize) -> bool {
        let value = &self.call.arguments[position].value;
        !matches!(value.kind, TypedExprKind::Leaf(_))
            && GivenFunction::new(self.program)
                .after_statements(value)
                .is_none()
    }

    fn result_may_lend(&self) -> bool {
        (self.call.callee.ty.parts().last())
            .is_some_and(|result| self.borrowing.may_include(result))
    }
}
