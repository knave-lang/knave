use rustc_hash::FxHashSet;

use super::planned_copies::PlannedCopies;
use super::site_copies::SiteCopies;
use crate::core::BindingId;

#[derive(Default)]
pub(in crate::types) struct CopyPlan {
    copying: FxHashSet<BindingId>,
    copies: PlannedCopies,
    sites: SiteCopies,
}

impl CopyPlan {
    pub(in crate::types::field_copies) fn new(
        copying: FxHashSet<BindingId>,
        copies: PlannedCopies,
        sites: SiteCopies,
    ) -> Self {
        Self {
            copying,
            copies,
            sites,
        }
    }

    pub(in crate::types) fn joined(self, known: &Self) -> Self {
        let mut sites = known.sites.clone();
        sites.complete(self.sites);
        let copies = self.copies.completed(&known.copies);
        let copying = self.copying.union(&known.copying).copied().collect();
        Self::new(copying, copies, sites)
    }

    pub(in crate::types) fn copies(&self) -> &PlannedCopies {
        &self.copies
    }

    pub(in crate::types) fn copying(&self) -> &FxHashSet<BindingId> {
        &self.copying
    }

    pub(in crate::types::field_copies) fn sites(&self) -> &SiteCopies {
        &self.sites
    }

    pub(in crate::types) fn serves(&self, reader: BindingId) -> bool {
        self.copies.of(reader).next().is_some()
    }

    pub(in crate::types) fn extends(&self, known: &Self) -> bool {
        !self.copying.is_subset(&known.copying) || self.sites.extends(&known.sites)
    }
}
