use super::type_memo::TypeMemo;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    BorrowingTypes, CopyRules, TemplateTies, Type, TypedExpr, TypedExprKind, TypedProgram,
    TypedStructExpr,
};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    copy: CopyRules<'p>,
    moved: TypeMemo,
    borrowing: TypeMemo,
}

impl<'p> LoanRules<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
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

    pub fn reads_through_a_stored_reference(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stores_reference(&owner.ty, &label.name)
                    || self.reads_through_a_stored_reference(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    fn stores_reference(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }

    pub fn holds_a_borrow(&self, ty: &Type) -> bool {
        self.borrowing
            .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }
}
