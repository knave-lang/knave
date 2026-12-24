use super::borrow_holding_types::BorrowHoldingTypes;
use super::type_memo::TypeMemo;
use crate::ownership::call_ties::CallTies;
use crate::ownership::coerced_reads::CoercedReads;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::loan_slots::FieldReads;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{CopyRules, Type, TypedExpr, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: Box<dyn KeptBorrows + 'p>,
    coerced: CoercedReads<'p>,
    fields: FieldReads<'p>,
    copy: CopyRules<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        ties: impl CallTies + 'p,
        kept: impl KeptBorrows + 'p,
    ) -> Self {
        Self {
            program,
            ties: Box::new(ties),
            kept: Box::new(kept),
            coerced: CoercedReads::new(program),
            fields: FieldReads::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
            moved: TypeMemo::default(),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_borrows(&self) -> &(dyn KeptBorrows + 'p) {
        self.kept.as_ref()
    }

    pub fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        self.coerced.layers_coerced_away(read, self.kept_borrows())
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(self.program.declarations.types().structs(), &self.copy)
    }

    pub fn fields(&self) -> &FieldReads<'p> {
        &self.fields
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
