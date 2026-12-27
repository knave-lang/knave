use rustc_hash::FxHashMap;

use super::searched_borrow::SearchedBorrow;

#[derive(Default)]
pub(super) struct BorrowVerdicts<'e> {
    verdicts: FxHashMap<SearchedBorrow<'e>, bool>,
    open: Vec<SearchedBorrow<'e>>,
    positions: FxHashMap<SearchedBorrow<'e>, usize>,
    cycle_starts: Vec<usize>,
}

impl<'e> BorrowVerdicts<'e> {
    pub(super) fn known(&self, borrow: SearchedBorrow<'e>) -> Option<bool> {
        self.verdicts.get(&borrow).copied()
    }

    pub(super) fn is_open(&self, borrow: SearchedBorrow<'e>) -> bool {
        self.positions.contains_key(&borrow)
    }

    pub(super) fn open(&mut self, borrow: SearchedBorrow<'e>) {
        let position = self.open.len();
        self.positions.insert(borrow, position);
        self.open.push(borrow);
        self.cycle_starts.push(position);
    }

    pub(super) fn join_cycle_of(&mut self, open: SearchedBorrow<'e>) {
        let position = self.positions[&open];
        while (self.cycle_starts.last()).is_some_and(|start| *start > position) {
            self.cycle_starts.pop();
        }
    }

    pub(super) fn close_cycle_of(
        &mut self,
        borrow: SearchedBorrow<'e>,
    ) -> Option<Vec<SearchedBorrow<'e>>> {
        let start = self.positions[&borrow];
        if self.cycle_starts.last() != Some(&start) {
            return None;
        }
        self.cycle_starts.pop();
        let members = self.open.split_off(start);
        for member in &members {
            self.positions.remove(member);
        }
        Some(members)
    }

    pub(super) fn mark_short(&mut self, borrow: SearchedBorrow<'e>) {
        self.verdicts.insert(borrow, true);
    }

    pub(super) fn mark_long(&mut self, borrow: SearchedBorrow<'e>) {
        self.verdicts.insert(borrow, false);
    }
}
