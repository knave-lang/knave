use super::borrow_holding_types::BorrowHoldingTypes;
use super::kept_reads::KeptReads;
use super::type_memo::TypeMemo;
use crate::ownership::call_ties::CallTies;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::loan_slots::FieldReads;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: KeptReads<'p>,
    fields: FieldReads<'p>,
    copy: InstantiatedCopies<'p>,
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
            kept: KeptReads::new(program, kept),
            fields: FieldReads::new(program),
            copy: InstantiatedCopies::new(program),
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

    pub fn kept_reads(&self) -> &KeptReads<'p> {
        &self.kept
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(
            self.program.declarations.types().structs(),
            self.copy.rules(),
        )
    }

    pub fn fields(&self) -> &FieldReads<'p> {
        &self.fields
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
