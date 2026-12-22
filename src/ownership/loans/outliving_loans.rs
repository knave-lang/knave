use super::body_record::BodyRecord;
use super::kept_loan::KeptLoan;
use super::lent_temporary_value::LentTemporaryValue;
use super::live_loan_finder::LiveLoanFinder;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::stored_place::StoredPlace;
use crate::core::BindingId;

pub struct OutlivingLoans<'f> {
    record: &'f BodyRecord<'f>,
}

impl<'f> OutlivingLoans<'f> {
    pub fn of(record: &'f BodyRecord<'f>) -> Self {
        Self { record }
    }

    pub fn returned_temporaries(&self) -> Vec<LentTemporaryValue> {
        if self.record.loans.temporaries().is_empty() {
            return Vec::new();
        }
        self.record
            .regions
            .of_holdings(&self.record.returned)
            .into_iter()
            .filter_map(|loan| self.record.loans.loan(loan).temporary())
            .collect()
    }

    pub fn kept_temporaries(&self) -> Vec<KeptLoan> {
        if self.record.loans.temporaries().is_empty() {
            return Vec::new();
        }
        let finder = LiveLoanFinder::of(self.record);
        let dropped = self.record.outlived.drops.iter().filter_map(|dropped| {
            let facts = self.record.graph.facts(dropped.point);
            self.kept(dropped.loan, finder.holder(dropped.loan, &facts)?)
        });
        let outliving = (self.loans_stored_outside().into_iter())
            .filter_map(|(target, loan)| self.kept(loan, LoanHolder::Value(target)));
        dropped.chain(outliving).collect()
    }

    pub fn places_stored_outside(&self) -> Vec<StoredPlace<'f>> {
        (self.loans_stored_outside().into_iter())
            .filter_map(|(target, loan)| {
                let place = self.record.loans.loan(loan).lending()?.lent();
                Some(StoredPlace { target, place })
            })
            .collect()
    }

    fn loans_stored_outside(&self) -> Vec<(BindingId, LoanId)> {
        (self.record.outlived.stored.iter())
            .filter(|stored| !self.binds(stored.target))
            .flat_map(|stored| {
                let loans = self.record.regions.of_holdings(&stored.held);
                loans.into_iter().map(|loan| (stored.target, loan))
            })
            .collect()
    }

    fn kept(&self, loan: LoanId, holder: LoanHolder) -> Option<KeptLoan> {
        let temporary = self.record.loans.loan(loan).temporary()?;
        Some(KeptLoan { temporary, holder })
    }

    fn binds(&self, binding: BindingId) -> bool {
        let graph = &self.record.graph;
        (graph.points()).any(|(point, _)| graph.defines(point, binding))
    }
}
