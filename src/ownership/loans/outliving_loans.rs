use std::collections::BTreeSet;

use super::body_record::BodyRecord;
use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::keeper::Keeper;
use super::kept_loan::{KeptBorrow, KeptLoan};
use super::lent_temporary_value::LentTemporaryValue;
use super::live_loan_finder::LiveLoanFinder;
use super::loan_id::LoanId;
use super::scope_end::{DroppedLoan, DroppedOwner, ScopeEnd};
use super::stored_place::StoredPlace;
use crate::core::BindingId;
use crate::types::TypedLambda;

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

    pub fn kept_loans(&self) -> Vec<KeptLoan<'f>> {
        let mut kept = self.dropped_while_kept();
        kept.extend(self.temporaries_stored_outside());
        kept
    }

    pub fn places_stored_outside(&self) -> Vec<StoredPlace<'f>> {
        (self.loans_stored_outside().into_iter())
            .filter_map(|(target, loan)| {
                let place = self.record.loans.loan(loan).lending()?.lent();
                Some(StoredPlace { target, place })
            })
            .collect()
    }

    pub fn arguments_stored_outside(&self, lambda: &TypedLambda) -> Vec<KeptLoan<'f>> {
        (self.record.outlived.stored.iter())
            .filter(|stored| !self.binds(stored.target))
            .flat_map(|stored| {
                let reached = self.values_reached_from(&stored.held);
                (lambda.params.iter())
                    .filter(move |parameter| parameter.ty.is_reference())
                    .filter(move |parameter| reached.contains(&parameter.binding))
                    .map(|parameter| KeptLoan {
                        lent: KeptBorrow::Argument {
                            stored: stored.written_at,
                            parameter: parameter.span,
                        },
                        keeper: Keeper::Value(stored.target),
                    })
            })
            .collect()
    }

    fn values_reached_from(&self, held: &Holdings) -> BTreeSet<BindingId> {
        let mut reached = BTreeSet::new();
        let mut pending: Vec<BindingId> = held.values().map(|value| value.binding()).collect();
        while let Some(value) = pending.pop() {
            if reached.insert(value) {
                let sources = self.record.regions.sources(value);
                pending.extend(sources.map(|source| source.binding()));
            }
        }
        reached
    }

    fn dropped_while_kept(&self) -> Vec<KeptLoan<'f>> {
        if self.record.outlived.ends.is_empty() {
            return Vec::new();
        }
        let holders = HoldersByLoan::of(&self.record.regions);
        let ends: Vec<EndedScope<'f>> = (self.record.outlived.ends.iter())
            .map(|end| EndedScope::of(end, self.record))
            .filter(|end| end.may_keep_a_loan(&holders))
            .collect();
        if ends.is_empty() {
            return Vec::new();
        }
        let finder = LiveLoanFinder::of(self.record);
        ends.iter().flat_map(|end| end.kept(&finder)).collect()
    }

    fn temporaries_stored_outside(&self) -> Vec<KeptLoan<'f>> {
        (self.loans_stored_outside().into_iter())
            .filter_map(|(target, loan)| {
                Some(KeptLoan {
                    lent: KeptBorrow::Temporary(self.record.loans.loan(loan).temporary()?),
                    keeper: Keeper::Value(target),
                })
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

    fn binds(&self, binding: BindingId) -> bool {
        let graph = &self.record.graph;
        (graph.points()).any(|(point, _)| graph.defines(point, binding))
    }
}

struct EndedScope<'f> {
    record: &'f BodyRecord<'f>,
    end: &'f ScopeEnd,
    yielded: BTreeSet<LoanId>,
}

impl<'f> EndedScope<'f> {
    fn of(end: &'f ScopeEnd, record: &'f BodyRecord<'f>) -> Self {
        let yielded = (end.yielded.as_ref())
            .map(|yielded| record.regions.of_holdings(&yielded.held))
            .unwrap_or_default();
        Self {
            record,
            end,
            yielded,
        }
    }

    fn may_keep_a_loan(&self, holders: &HoldersByLoan) -> bool {
        (self.end.dropped.iter()).any(|dropped| {
            self.yielded.contains(&dropped.loan) || holders.holders(dropped.loan).next().is_some()
        })
    }

    fn kept(&self, finder: &LiveLoanFinder<'f>) -> Vec<KeptLoan<'f>> {
        (self.end.dropped.iter())
            .filter_map(|dropped| {
                Some(KeptLoan {
                    keeper: self.keeper(dropped, finder)?,
                    lent: self.borrow(dropped)?,
                })
            })
            .collect()
    }

    fn keeper(&self, dropped: &DroppedLoan, finder: &LiveLoanFinder<'f>) -> Option<Keeper> {
        if dropped.value.may_be_read_past() {
            return self.whole_result_keeper(dropped.loan);
        }
        (finder.value_holding(dropped.loan, self.end.point))
            .map(Keeper::Value)
            .or_else(|| self.result_keeper(dropped.loan))
    }

    fn whole_result_keeper(&self, loan: LoanId) -> Option<Keeper> {
        let call = self.end.yielded.as_ref()?.call;
        let lent = self.record.loans.loan(loan).lending()?.lent().span();
        self.result_keeper(loan).filter(|_| call.passes_whole(lent))
    }

    fn result_keeper(&self, loan: LoanId) -> Option<Keeper> {
        let yielded = self.end.yielded.as_ref()?;
        (self.yielded.contains(&loan)).then_some(Keeper::Form(yielded.form))
    }

    fn borrow(&self, dropped: &DroppedLoan) -> Option<KeptBorrow<'f>> {
        let loan = self.record.loans.loan(dropped.loan);
        match dropped.value {
            DroppedOwner::Temporary(_) => loan.temporary().map(KeptBorrow::Temporary),
            DroppedOwner::Local(owner) => Some(KeptBorrow::Local {
                place: loan.lending()?.lent(),
                owner: owner.named_at,
                built_at: owner.built_at,
            }),
        }
    }
}
