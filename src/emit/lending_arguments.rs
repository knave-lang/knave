mod plain_values;
mod taken_arguments;
mod visible_drops;

use visible_drops::VisibleDrops;

use super::given_function::GivenFunction;
use crate::ownership::block_calls::HeldLoans;
use crate::types::{OpaqueTypes, PassedCall, Type, TypedExprKind, TypedProgram};

pub(super) struct LendingArguments<'a> {
    program: &'a TypedProgram,
    call: PassedCall<'a>,
}

impl<'a> LendingArguments<'a> {
    pub(super) fn new(program: &'a TypedProgram, call: PassedCall<'a>) -> Self {
        Self { program, call }
    }

    pub(super) fn need_a_match(&self, conflicting: &[usize], movable: &[usize]) -> bool {
        self.any(conflicting, |ty| self.hides_its_borrow(ty))
            || self.result_may_lend() && self.any(movable, |ty| self.may_lend(ty))
            || self.drop_a_temporary_visibly(movable)
    }

    pub(super) fn keep_a_broken_loan(&self, kept: &[usize], early: &[usize]) -> bool {
        (kept.iter()).any(|holder| {
            (early.iter())
                .filter(|later| *later > holder)
                .any(|later| self.keeps_a_loan_broken_by(*holder, *later))
        })
    }

    fn keeps_a_loan_broken_by(&self, holder: usize, later: usize) -> bool {
        let later = &self.call.arguments[later].value;
        let loans = HeldLoans::new(self.program);
        VisibleDrops::among(self.program, |temporary| {
            self.may_lend(&temporary.ty) && loans.are_broken(temporary, later)
        })
        .follow_argument(self.call, holder)
    }

    pub(super) fn drop_a_temporary_visibly(&self, positions: &[usize]) -> bool {
        let drops = VisibleDrops::new(self.program);
        (positions.iter()).any(|position| drops.follow_argument(self.call, *position))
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
        (self.call.callee.ty.parts().last()).is_some_and(|result| self.may_lend(result))
    }

    fn may_lend(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.hides_its_borrow(ty)
    }

    fn hides_its_borrow(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty, Type::Function(..)) || OpaqueTypes::new(rust_types).occur_in(ty)
    }
}
