use super::type_memo::TypeMemo;
use crate::types::{BorrowingTypes, Pipelines, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    keeping_a_borrow: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            keeping_a_borrow: TypeMemo::default(),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .keeping_a_borrow
                .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}
