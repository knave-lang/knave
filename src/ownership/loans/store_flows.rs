use std::collections::BTreeSet;

use super::call_holdings::CallHoldings;
use super::holdings::Holdings;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::value_regions::ValueRegions;
use crate::core::{BindingId, ReferenceKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredSource {
    Temporary,
    LentPlace(BindingId),
    HeldBy(BindingId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFlow {
    pub source: StoredSource,
    pub holder: BindingId,
}

pub struct StoreFlows<'b> {
    loans: &'b LoanTable<'b>,
    regions: &'b ValueRegions<'b>,
}

impl<'b> StoreFlows<'b> {
    pub fn new(loans: &'b LoanTable<'b>, regions: &'b ValueRegions<'b>) -> Self {
        Self { loans, regions }
    }

    pub fn after(&self, calls: &[CallHoldings]) -> Vec<StoreFlow> {
        let mut flows: Vec<StoreFlow> = (calls.iter())
            .flat_map(|call| self.stored_by(call))
            .collect();
        flows.extend(self.between_values());
        flows.extend(self.between_places_and_holders());
        flows
    }

    fn stored_by(&self, call: &CallHoldings) -> Vec<StoreFlow> {
        let changed = self.changed_by(call);
        if changed.is_empty() {
            return Vec::new();
        }
        let sources = self.sources_in(&call.held);
        (changed.into_iter())
            .flat_map(|holder| {
                (sources.iter())
                    .filter(move |source| **source != StoredSource::LentPlace(holder))
                    .map(move |source| StoreFlow {
                        source: *source,
                        holder,
                    })
            })
            .collect()
    }

    fn changed_by(&self, call: &CallHoldings) -> BTreeSet<BindingId> {
        [&call.held, &call.lent]
            .into_iter()
            .flat_map(|held| self.loans_in(held))
            .filter_map(|loan| self.exclusive_root(loan))
            .collect()
    }

    fn sources_in(&self, held: &Holdings) -> Vec<StoredSource> {
        let lent = (self.loans_in(held)).filter_map(|loan| self.source_lending(loan));
        let values = (held.values()).map(|value| StoredSource::HeldBy(value.binding()));
        lent.chain(values).collect()
    }

    fn loans_in<'h>(&'h self, held: &'h Holdings) -> impl Iterator<Item = LoanId> + 'h {
        (self.regions.layers_of_holdings(held)).map(|(_, loan)| loan)
    }

    fn source_lending(&self, loan: LoanId) -> Option<StoredSource> {
        if loan.lends_a_temporary() {
            return Some(StoredSource::Temporary);
        }
        let lent = self.loans.place_loan(loan)?;
        Some(StoredSource::LentPlace(Self::root_of(lent)))
    }

    fn exclusive_root(&self, loan: LoanId) -> Option<BindingId> {
        let lent = self.loans.place_loan(loan)?;
        let kind = ReferenceKind::from(lent.lending());
        (kind == ReferenceKind::Mutable).then(|| Self::root_of(lent))
    }

    fn root_of(loan: &Loan) -> BindingId {
        loan.lending().lent().root()
    }

    fn between_values(&self) -> impl Iterator<Item = StoreFlow> + '_ {
        (self.regions.sources().flows()).map(|(holder, value)| StoreFlow {
            source: StoredSource::HeldBy(value.binding()),
            holder,
        })
    }

    fn between_places_and_holders(&self) -> impl Iterator<Item = StoreFlow> + '_ {
        (self.regions.held()).flat_map(|(holder, loan)| {
            let lent = self.loans.place_loan(loan).map(Self::root_of);
            let changed = self.exclusive_root(loan);
            let read = lent.map(|root| StoreFlow {
                source: StoredSource::HeldBy(root),
                holder,
            });
            let written = changed.map(|root| StoreFlow {
                source: StoredSource::HeldBy(holder),
                holder: root,
            });
            read.into_iter().chain(written)
        })
    }
}
