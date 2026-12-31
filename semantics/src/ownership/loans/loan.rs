use super::lending::Lending;
use super::point_id::PointId;
use super::waiting::LoanLife;
use crate::core::BindingId;

pub struct Loan {
    lending: Lending,
    life: LoanLife,
}

impl Loan {
    pub fn new(lending: Lending, made_at: PointId) -> Self {
        Self {
            lending,
            life: LoanLife::starting_at(made_at),
        }
    }

    pub fn lending(&self) -> &Lending {
        &self.lending
    }

    pub fn life(&self) -> &LoanLife {
        &self.life
    }

    pub fn life_mut(&mut self) -> &mut LoanLife {
        &mut self.life
    }

    pub fn root(&self) -> BindingId {
        self.lending.lent().root()
    }

    pub fn may_be_pending_at(&self, point: PointId) -> bool {
        !self.lending.lent().is_exclusive() || self.life.made_at() < point
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.lending.lent().source_order()
    }
}
