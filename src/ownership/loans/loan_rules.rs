use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use crate::ownership::call_ties::CallTies;
use crate::types::{
    BorrowingTypes, CopyRules, Pipelines, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    copy: CopyRules<'p>,
    pipelines: Pipelines<'p>,
    moved: TypeMemo,
    borrowing: TypeMemo,
}

impl<'p> LoanRules<'p> {
    pub fn new(program: &'p TypedProgram, ties: impl CallTies + 'p) -> Self {
        Self {
            program,
            ties: Box::new(ties),
            copy: CopyRules::new(&program.declarations, &program.generics),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            moved: TypeMemo::default(),
            borrowing: TypeMemo::default(),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn ties(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        self.ties.of(callee)
    }

    pub fn opaque_result_captures(&self, callee: &TypedExpr) -> Vec<usize> {
        self.ties
            .opaque_result_captures(callee, &|ty| self.can_keep_a_closure(ty))
    }

    pub fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.ties.as_ref())
    }

    pub fn holds_a_borrow(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .borrowing
                .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}
