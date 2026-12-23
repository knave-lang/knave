use super::loan_shapes::LoanShapes;
use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use crate::ownership::result_ties::ResultTies;
use crate::types::{BorrowingTypes, CopyRules, Pipelines, Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    shapes: LoanShapes<'p>,
    copy: CopyRules<'p>,
    pipelines: Pipelines<'p>,
    moved: TypeMemo,
    borrowing: TypeMemo,
}

impl<'p> LoanRules<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            shapes: LoanShapes::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            moved: TypeMemo::default(),
            borrowing: TypeMemo::default(),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn result_ties(&self) -> &ResultTies<'p> {
        &self.ties
    }

    pub fn shapes(&self) -> &LoanShapes<'p> {
        &self.shapes
    }

    pub fn stored_references(&self) -> StoredReferences<'p> {
        StoredReferences::new(self.program)
    }

    pub fn holds_a_borrow(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
            || self
                .borrowing
                .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }

    pub fn pipelines(&self) -> &Pipelines<'p> {
        &self.pipelines
    }
}
