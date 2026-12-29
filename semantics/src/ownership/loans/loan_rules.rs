use super::borrow_holding_types::BorrowHoldingTypes;
use super::kept_reads::KeptReads;
use super::owned_types::OwnedTypes;
use super::value_detail::ValueDetail;
use crate::ownership::call_ties::CallTies;
use crate::ownership::update_bases::UpdateBases;

pub struct LoanRules<'p> {
    ties: Box<dyn CallTies + 'p>,
    kept: KeptReads<'p>,
    values: Box<dyn ValueDetail + 'p>,
    owned: OwnedTypes<'p>,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        values: impl ValueDetail + 'p,
        ties: impl CallTies + 'p,
        kept: KeptReads<'p>,
    ) -> Self {
        let program = kept.program();
        Self {
            ties: Box::new(ties),
            kept,
            values: Box::new(values),
            owned: OwnedTypes::new(program),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn owned_types(&self) -> &OwnedTypes<'p> {
        &self.owned
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_reads(&self) -> &KeptReads<'p> {
        &self.kept
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        let program = self.values.fields().parts().program();
        UpdateBases::new(
            program.declarations.types().structs(),
            self.owned.copy_rules(),
        )
    }

    pub fn values(&self) -> &(dyn ValueDetail + 'p) {
        self.values.as_ref()
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
