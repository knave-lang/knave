use super::borrow_holding_types::BorrowHoldingTypes;
use super::drop_rules::DropRules;
use super::stored_references::StoredReferences;
use super::type_memo::TypeMemo;
use crate::ownership::call_ties::CallTies;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{Type, TypedProgram};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    traced: TracedBorrows<'p>,
    drops: DropRules<'p>,
    one_lifetime: OneLifetimeStructs<'p>,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    borrow_holding: BorrowHoldingTypes<'p>,
}

pub struct TracedBorrows<'p> {
    pub ties: Box<dyn CallTies + 'p>,
    pub kept: Box<dyn KeptBorrows + 'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        ties: impl CallTies + 'p,
        kept: impl KeptBorrows + 'p,
    ) -> Self {
        Self {
            program,
            traced: TracedBorrows {
                ties: Box::new(ties),
                kept: Box::new(kept),
            },
            drops: DropRules::new(program),
            one_lifetime: OneLifetimeStructs::new(program),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn traced(&self) -> &TracedBorrows<'p> {
        &self.traced
    }

    pub fn drops(&self) -> &DropRules<'p> {
        &self.drops
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(
            self.program.declarations.types().structs(),
            self.copy.rules(),
        )
    }

    pub fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.traced.kept.as_ref(), &self.one_lifetime)
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
