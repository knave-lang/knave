use rustc_hash::FxHashSet;

use super::store_flows::{StoreFlow, StoredSource};
use crate::core::BindingId;
use crate::ownership::owned_values::OwnedValues;

#[derive(Default)]
pub struct StoredLoans<'e> {
    flows: Vec<StoreFlow>,
    owned: Vec<OwnedValues<'e>>,
}

impl<'e> StoredLoans<'e> {
    pub fn add(&mut self, owned: OwnedValues<'e>, flows: Vec<StoreFlow>) {
        self.owned.push(owned);
        self.flows.extend(flows);
    }

    pub fn holders(&self) -> FxHashSet<BindingId> {
        let mut holders: FxHashSet<BindingId> = (self.flows.iter())
            .filter(|flow| self.lends_a_dropped_value(flow.source))
            .map(|flow| flow.holder)
            .collect();
        while !holders.is_empty() && self.spread(&mut holders) {}
        holders
    }

    fn lends_a_dropped_value(&self, source: StoredSource) -> bool {
        match source {
            StoredSource::Temporary => true,
            StoredSource::LentPlace(root) => {
                (self.owned.iter()).any(|owned| owned.of(root).is_some())
            }
            StoredSource::HeldBy(_) => false,
        }
    }

    fn spread(&self, holders: &mut FxHashSet<BindingId>) -> bool {
        let known = holders.len();
        for flow in &self.flows {
            if matches!(flow.source, StoredSource::HeldBy(value) if holders.contains(&value)) {
                holders.insert(flow.holder);
            }
        }
        holders.len() > known
    }
}
