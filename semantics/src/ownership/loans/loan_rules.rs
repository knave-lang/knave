use super::borrow_holding_types::BorrowHoldingTypes;
use super::call_rules::drop_rules::DropRules;
use super::kept_reads::KeptReads;
use super::locals::OwnedTypes;
use super::value_detail::ValueDetail;
use crate::ownership::call_ties::CallTies;

pub struct LoanRules<'p> {
    ties: Box<dyn CallTies + 'p>,
    kept: KeptReads<'p>,
    values: Box<dyn ValueDetail + 'p>,
    owned: OwnedTypes<'p>,
    borrow_holding: BorrowHoldingTypes<'p>,
    drops: DropRules<'p>,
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
            drops: DropRules::new(program),
        }
    }

    pub fn owned_types(&self) -> &OwnedTypes<'p> {
        &self.owned
    }

    pub fn drops(&self) -> &DropRules<'p> {
        &self.drops
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_reads(&self) -> &KeptReads<'p> {
        &self.kept
    }

    pub fn values(&self) -> &(dyn ValueDetail + 'p) {
        self.values.as_ref()
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
