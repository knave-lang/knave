use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::value_regions::ValueRegions;
use super::value_write::ValueWrite;
use crate::core::BindingId;

pub struct Stores<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub regions: &'b ValueRegions,
}

impl Stores<'_> {
    pub fn writes(&self) -> Vec<ValueWrite> {
        let made = self.loans_by_point();
        (self.graph.points())
            .flat_map(|(point, facts)| {
                let made_here = made.get(&point).into_iter().flatten();
                let lent = facts.received().iter().chain(made_here).copied().collect();
                self.writes_at(&facts, &lent)
            })
            .collect()
    }

    fn loans_by_point(&self) -> FxHashMap<PointId, Vec<LoanId>> {
        let mut made: FxHashMap<PointId, Vec<LoanId>> = FxHashMap::default();
        for loan in self.loans.ids() {
            let point = self.loans.loan(loan).made_at();
            made.entry(point).or_default().push(loan);
        }
        made
    }

    fn writes_at(&self, facts: &PointFacts<'_>, lent: &BTreeSet<LoanId>) -> Vec<ValueWrite> {
        (self.targets_at(facts, lent).into_iter())
            .map(|binding| ValueWrite {
                point: facts.point(),
                binding,
                held: self.stored_into(binding, facts, lent),
            })
            .collect()
    }

    fn stored_into(
        &self,
        target: BindingId,
        facts: &PointFacts<'_>,
        lent: &BTreeSet<LoanId>,
    ) -> Holdings {
        let loans = (lent.iter())
            .filter(|loan| self.root_lent_by(**loan) != target)
            .map(|loan| Holdings::from(*loan));
        let values = (self.graph.used_values(facts.point()))
            .filter(|value| *value != target && !self.changed_through(*value).contains(&target))
            .map(|value| Holdings::from(HeldValue::of(value)));
        loans
            .chain(values)
            .fold(Holdings::default(), Holdings::merged)
    }

    fn targets_at(&self, facts: &PointFacts<'_>, lent: &BTreeSet<LoanId>) -> BTreeSet<BindingId> {
        let changed = self
            .lent_as_mut(lent)
            .filter(|(loan, root)| Self::can_store_into(facts, *loan, *root))
            .map(|(_, root)| root);
        let mut targets: BTreeSet<BindingId> = changed.collect();
        let through: Vec<BindingId> = (targets.iter())
            .flat_map(|value| self.changed_through(*value))
            .collect();
        targets.extend(through);
        targets
    }

    fn can_store_into(facts: &PointFacts<'_>, loan: LoanId, root: BindingId) -> bool {
        let captured_by_a_closure = !facts.received().contains(&loan);
        captured_by_a_closure || facts.use_of(root).is_some()
    }

    fn changed_through(&self, value: BindingId) -> Vec<BindingId> {
        let held = (self.regions).of_holdings(&Holdings::from(HeldValue::of(value)));
        self.lent_as_mut(&held).map(|(_, root)| root).collect()
    }

    fn lent_as_mut<'s>(
        &'s self,
        loans: &'s BTreeSet<LoanId>,
    ) -> impl Iterator<Item = (LoanId, BindingId)> + 's {
        (loans.iter())
            .filter(|loan| self.loans.loan(**loan).lending().is_exclusive())
            .map(|loan| (*loan, self.root_lent_by(*loan)))
    }

    fn root_lent_by(&self, loan: LoanId) -> BindingId {
        self.loans.loan(loan).lending().lent().root()
    }
}
