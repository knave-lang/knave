use super::body_record::BodyRecord;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_partners::LoanPartners;
use super::losses::Received;
use super::lost_lenders::LostLenders;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;
use crate::types::TypedExpr;

pub struct LostLoans<'b> {
    record: &'b BodyRecord<'b>,
    received: &'b [Received<'b>],
    lenders: &'b LostLenders,
    partners: LoanPartners,
}

impl<'b> LostLoans<'b> {
    pub fn new(
        (record, received): (&'b BodyRecord<'b>, &'b [Received<'b>]),
        lenders: &'b LostLenders,
        partners: LoanPartners,
    ) -> Self {
        Self {
            record,
            received,
            lenders,
            partners,
        }
    }

    pub fn lenders(&self) -> &LostLenders {
        self.lenders
    }

    pub fn held_by(&self, binding: BindingId) -> Vec<LoanId> {
        self.among(&Holdings::from(HeldValue::of(binding)))
    }

    pub fn returned(&self) -> Holdings {
        (self.among(&self.record.returned).into_iter())
            .map(|loan| Holdings::from((Slot::ANYWHERE, loan)))
            .fold(Holdings::default(), Holdings::merged)
    }

    pub fn received_by(&self, callee: &TypedExpr) -> Vec<LoanId> {
        (self.received.iter())
            .filter(|received| std::ptr::eq(received.callee, callee))
            .flat_map(|received| self.among(&received.held))
            .collect()
    }

    fn among(&self, held: &Holdings) -> Vec<LoanId> {
        (self.record.regions_without_replacements().of_holdings(held))
            .into_iter()
            .filter(|loan| self.is_lost(*loan))
            .map(|loan| self.partners.of(loan))
            .collect()
    }

    fn is_lost(&self, loan: LoanId) -> bool {
        (self.record.loans.lender_of(loan)).is_some_and(|lender| self.lenders.include(lender))
    }
}
