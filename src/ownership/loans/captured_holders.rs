use rustc_hash::{FxHashMap, FxHashSet};

use super::loans_beside_closures::LoansBesideClosures;
use super::taking_closure::TakingClosure;
use crate::core::BindingId;

pub struct CapturedHolders<'c, 'w> {
    closures: &'c [TakingClosure<'w>],
    held: FxHashMap<BindingId, FxHashSet<usize>>,
}

impl<'c, 'w> CapturedHolders<'c, 'w> {
    pub fn among(closures: &'c [TakingClosure<'w>], beside: &LoansBesideClosures<'_>) -> Self {
        let made_at: FxHashMap<_, _> = (closures.iter().enumerate())
            .map(|(index, taking)| (taking.closure.made_at(), index))
            .collect();
        let mut held: FxHashMap<BindingId, FxHashSet<usize>> = FxHashMap::default();
        for loan in beside.loans.ids() {
            let lender = made_at.get(&beside.loans.loan(loan).made_at()).copied();
            for holder in beside.holders.holders(loan) {
                held.entry(holder).or_default().extend(lender);
            }
        }
        Self { closures, held }
    }

    pub fn hold(&self, holder: BindingId, taking: &TakingClosure<'_>) -> bool {
        (self.held.get(&holder).into_iter().flatten())
            .any(|index| self.closures[*index].closure.made_at() == taking.closure.made_at())
    }

    pub fn may_be_copied(&self, taking: &TakingClosure<'_>) -> bool {
        let behind = (taking.taken.captured_locals().iter())
            .flat_map(|captured| self.closures_behind(*captured));
        !taking.owns_a_capture
            && self.takes_only_closures(taking)
            && (behind.into_iter()).all(|held| self.takes_only_closures(held))
    }

    fn takes_only_closures(&self, taking: &TakingClosure<'_>) -> bool {
        !taking.taken.change_or_take_without_a_report()
            && (taking.taken.moved_or_changed().iter())
                .all(|place| self.held.contains_key(&place.root()))
    }

    pub fn closures_behind(&self, holder: BindingId) -> Vec<&'c TakingClosure<'w>> {
        let mut behind = FxHashSet::default();
        let mut pending = vec![holder];
        while let Some(local) = pending.pop() {
            for &index in self.held.get(&local).into_iter().flatten() {
                if behind.insert(index) {
                    pending.extend(self.closures[index].taken.captured_locals());
                }
            }
        }
        (behind.into_iter())
            .map(|index| &self.closures[index])
            .collect()
    }
}
