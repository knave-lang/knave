use super::shared_lifetimes::SharedLifetimes;
use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    BorrowingTypes, CopyRules, Pipelines, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub enum HeldLayers {
    Nothing,
    Separate,
    OneLifetime,
}

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    shared_lifetimes: SharedLifetimes<'p>,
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
            shared_lifetimes: SharedLifetimes::new(program),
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
            .opaque_result_captures(callee, |ty| self.can_keep_a_closure(ty))
    }

    pub fn stored_references(&self) -> StoredReferences<'p> {
        StoredReferences::new(self.program)
    }

    pub fn held_layers(&self, value: &TypedExpr) -> HeldLayers {
        if !self.holds_a_borrow(&value.ty) {
            HeldLayers::Nothing
        } else if self.shared_lifetimes.span_the_layers_of(value, &self.ties) {
            HeldLayers::OneLifetime
        } else {
            HeldLayers::Separate
        }
    }

    fn holds_a_borrow(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .borrowing
                .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}
