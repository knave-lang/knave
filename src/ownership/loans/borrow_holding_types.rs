use super::type_memo::TypeMemo;
use crate::types::{BorrowingTypes, DeclaredTypes, Pipelines, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    declared: DeclaredTypes<'p>,
    keeping_a_borrow: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            declared: DeclaredTypes::new(program.declarations.types()),
            keeping_a_borrow: TypeMemo::default(),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .keeping_a_borrow
                .answer(ty, |ty| self.keeps_a_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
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
