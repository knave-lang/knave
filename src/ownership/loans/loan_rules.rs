use std::rc::Rc;

use super::borrow_holding_types::BorrowHoldingTypes;
use super::loan_premises::LoanPremises;
use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use super::walk_caution::WalkCaution;
use crate::ownership::call_ties::CallTies;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: Box<dyn KeptBorrows + 'p>,
    caution: Rc<dyn WalkCaution + 'p>,
    one_lifetime: OneLifetimeStructs<'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> From<LoanPremises<'p>> for LoanRules<'p> {
    fn from(premises: LoanPremises<'p>) -> Self {
        let program = premises.program;
        Self {
            program,
            borrow_holding: BorrowHoldingTypes::new(program, premises.caution.closure_holders()),
            ties: premises.ties,
            kept: premises.kept,
            caution: premises.caution,
            one_lifetime: OneLifetimeStructs::new(program),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
        }
    }
}

impl<'p> LoanRules<'p> {
    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn caution(&self) -> &(dyn WalkCaution + 'p) {
        self.caution.as_ref()
    }

    pub fn kept_borrows(&self) -> &(dyn KeptBorrows + 'p) {
        self.kept.as_ref()
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(
            self.program.declarations.types().structs(),
            self.copy.rules(),
        )
    }

    pub fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.kept.as_ref(), &self.one_lifetime)
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
