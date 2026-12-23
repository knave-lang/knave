use super::pattern_holdings::PatternHoldings;
use super::type_memo::TypeMemo;
use crate::ownership::loan_slots::FieldReads;
use crate::ownership::result_ties::ResultTies;
use crate::types::{BorrowingTypes, CopyRules, Pipelines, Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    fields: FieldReads<'p>,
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
            fields: FieldReads::new(program),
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

    pub fn fields(&self) -> &FieldReads<'p> {
        &self.fields
    }

    pub fn pattern_holdings(&self) -> PatternHoldings<'_, 'p> {
        PatternHoldings::new(self.program, self.fields.parts())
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
