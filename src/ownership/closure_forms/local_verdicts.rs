use rustc_hash::FxHashSet;

use super::sought_borrow::SoughtBorrow;
use crate::core::BindingId;

type SoughtLocal = (BindingId, SoughtBorrow);

#[derive(Default)]
pub(super) struct LocalVerdicts {
    short: FxHashSet<SoughtLocal>,
    long: FxHashSet<SoughtLocal>,
    pending: FxHashSet<SoughtLocal>,
}

impl LocalVerdicts {
    pub(super) fn is_short(&self, local: SoughtLocal) -> Option<bool> {
        let (_, sought) = local;
        if self.pending.contains(&local) {
            Some(sought.is_short_in_a_cycle())
        } else if self.short.contains(&local) {
            Some(true)
        } else {
            self.long.contains(&local).then_some(false)
        }
    }

    pub(super) fn begin(&mut self, local: SoughtLocal) {
        self.pending.insert(local);
    }

    pub(super) fn settle_as_short(&mut self, local: SoughtLocal) {
        self.pending.remove(&local);
        self.short.insert(local);
    }

    pub(super) fn settle_as_long(&mut self, local: SoughtLocal) {
        self.pending.remove(&local);
        self.forget_what_a_cycle_assumed();
        self.long.insert(local);
    }

    fn forget_what_a_cycle_assumed(&mut self) {
        self.short.clear();
    }
}
