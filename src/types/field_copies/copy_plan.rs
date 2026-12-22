use rustc_hash::FxHashSet;

use super::copy_key::CopyKey;
use super::planned_copy::PlannedCopy;
use crate::core::BindingId;

#[derive(Default)]
pub(in crate::types) struct CopyPlan {
    copying: FxHashSet<BindingId>,
    copies: Vec<PlannedCopy>,
}

impl CopyPlan {
    pub(in crate::types) fn new(copying: FxHashSet<BindingId>, copies: Vec<PlannedCopy>) -> Self {
        Self { copying, copies }
    }

    pub(in crate::types) fn copying(&self) -> &FxHashSet<BindingId> {
        &self.copying
    }

    pub(in crate::types) fn copies(&self) -> &[PlannedCopy] {
        &self.copies
    }

    pub(in crate::types) fn serves(&self, reader: BindingId) -> bool {
        (self.copies.iter()).any(|copy| copy.key.reader == reader)
    }

    pub(in crate::types) fn extends(&self, known: &Self) -> bool {
        let keys: FxHashSet<&CopyKey> = known.copies.iter().map(|copy| &copy.key).collect();
        let adds_a_copy = (self.copies.iter()).any(|copy| !keys.contains(&copy.key));
        adds_a_copy || self.pinned_copies() < known.pinned_copies()
    }

    fn pinned_copies(&self) -> usize {
        (self.copies.iter()).filter(|copy| copy.is_pinned()).count()
    }

    pub(in crate::types) fn copies_any(&self, definitions: &[BindingId]) -> bool {
        (definitions.iter()).any(|definition| self.copying.contains(definition))
    }

    pub(super) fn waives_bounds(&self, callee: BindingId, callers: &[BindingId]) -> bool {
        self.copying.contains(&callee) && !self.copies_any(callers)
    }
}
