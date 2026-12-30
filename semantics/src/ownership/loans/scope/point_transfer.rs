use std::ops::Range;

use rustc_hash::FxHashMap;

use super::fact_row::FactRow;
use super::fact_transfer::FactTransfer;
use crate::ownership::loans::point_id::PointId;

pub struct PointTransfer {
    facts: usize,
    ended: FxHashMap<PointId, FactRow>,
    started: FxHashMap<PointId, FactRow>,
}

impl PointTransfer {
    pub fn of(facts: usize) -> Self {
        Self {
            facts,
            ended: FxHashMap::default(),
            started: FxHashMap::default(),
        }
    }

    pub fn end(&mut self, point: PointId, facts: Range<usize>) {
        Self::set(self.facts, self.ended.entry(point).or_default(), facts);
    }

    pub fn start(&mut self, point: PointId, facts: Range<usize>) {
        Self::set(self.facts, self.started.entry(point).or_default(), facts);
    }

    fn set(size: usize, row: &mut FactRow, facts: Range<usize>) {
        if *row == FactRow::default() {
            *row = FactRow::sized(size);
        }
        for fact in facts {
            row.set(fact);
        }
    }
}

impl FactTransfer for PointTransfer {
    fn transfer(&self, point: PointId, facts: &mut FactRow) {
        if let Some(ended) = self.ended.get(&point) {
            facts.leave_out(ended);
        }
        if let Some(started) = self.started.get(&point) {
            facts.absorb(started);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PointTransfer;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::scope::fact_row::FactRow;
    use crate::ownership::loans::scope::fact_transfer::FactTransfer;

    struct TransferFixture;

    impl TransferFixture {
        const FACTS: usize = 3;

        fn left_by(transfer: &PointTransfer, held: usize) -> Vec<usize> {
            let mut facts = FactRow::sized(Self::FACTS);
            facts.set(held);
            transfer.transfer(PointId::ENTRY, &mut facts);
            (0..Self::FACTS)
                .filter(|fact| facts.contains(*fact))
                .collect()
        }
    }

    #[test]
    fn a_point_without_a_change_keeps_each_fact() {
        let transfer = PointTransfer::of(TransferFixture::FACTS);
        assert_eq!(TransferFixture::left_by(&transfer, 1), [1]);
    }

    #[test]
    fn a_point_ends_only_its_own_facts() {
        let mut transfer = PointTransfer::of(TransferFixture::FACTS);
        transfer.end(PointId::ENTRY, 0..2);
        assert!(TransferFixture::left_by(&transfer, 1).is_empty());
        assert_eq!(TransferFixture::left_by(&transfer, 2), [2]);
    }

    #[test]
    fn a_fact_that_ends_and_starts_at_one_point_holds_after_it() {
        let mut transfer = PointTransfer::of(TransferFixture::FACTS);
        transfer.end(PointId::ENTRY, 0..2);
        transfer.start(PointId::ENTRY, 1..2);
        assert_eq!(TransferFixture::left_by(&transfer, 0), [1]);
    }

    #[test]
    fn the_facts_of_two_starts_at_one_point_add_up() {
        let mut transfer = PointTransfer::of(TransferFixture::FACTS);
        transfer.start(PointId::ENTRY, 0..1);
        transfer.start(PointId::ENTRY, 2..3);
        assert_eq!(TransferFixture::left_by(&transfer, 1), [0, 1, 2]);
    }
}
