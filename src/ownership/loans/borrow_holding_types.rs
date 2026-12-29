use std::rc::Rc;

use super::loan_check_caution::LoanCheckCaution;
use super::type_memo::TypeMemo;
use super::walk_caution::WalkCaution;
use crate::types::{BorrowingTypes, DeclaredTypes, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    caution: Rc<dyn WalkCaution + 'p>,
    declared: DeclaredTypes<'p>,
    keeping_a_borrow: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self::cautioned(program, Rc::new(LoanCheckCaution))
    }

    pub fn cautioned(program: &'p TypedProgram, caution: Rc<dyn WalkCaution + 'p>) -> Self {
        Self {
            program,
            caution,
            declared: DeclaredTypes::new(program.declarations.types()),
            keeping_a_borrow: TypeMemo::default(),
        }
    }

    pub fn caution(&self) -> &(dyn WalkCaution + 'p) {
        self.caution.as_ref()
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .keeping_a_borrow
                .answer(ty, |ty| self.keeps_a_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        self.caution.closure_holders().include(ty, rust_types)
    }

    pub fn is_a_view(&self, ty: &Type) -> bool {
        self.declared.is_held_as_view(ty)
    }

    fn keeps_a_borrow(&self, ty: &Type) -> bool {
        BorrowingTypes::of(self.program).keeps_borrow(ty) || self.nests_a_view(ty)
    }

    fn nests_a_view(&self, ty: &Type) -> bool {
        self.is_a_view(ty)
            || matches!(ty, Type::Named(_, arguments)
                if arguments.iter().any(|argument| self.nests_a_view(argument)))
    }
}
