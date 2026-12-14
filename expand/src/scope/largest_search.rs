use super::ScopeSet;
use super::name_entry::NameEntry;
use super::phase::Phase;

pub(super) struct LargestSearch<'scopes> {
    scopes: &'scopes ScopeSet,
    phase: Phase,
    largest_size: usize,
}

impl<'scopes> LargestSearch<'scopes> {
    pub(super) fn new(scopes: &'scopes ScopeSet, phase: Phase) -> Self {
        Self {
            scopes,
            phase,
            largest_size: 0,
        }
    }

    pub(super) fn search<'entries>(
        &mut self,
        sorted_by_anchor: &'entries [NameEntry],
        visit: &mut impl FnMut(&'entries NameEntry),
    ) {
        let reachable = self.reachable(sorted_by_anchor);
        for entry in reachable.iter().rev() {
            if self.is_smaller_than_the_largest_visible(entry) {
                return;
            }
            if entry.is_visible_from_scopes(self.scopes, self.phase) {
                self.largest_size = self.largest_size.max(entry.scopes().len());
                visit(entry);
            }
        }
    }

    fn reachable<'entries>(&self, sorted: &'entries [NameEntry]) -> &'entries [NameEntry] {
        let largest = self.scopes.largest();
        &sorted[..sorted.partition_point(|entry| entry.anchor() <= largest)]
    }

    fn is_smaller_than_the_largest_visible(&self, entry: &NameEntry) -> bool {
        let most_scopes_it_can_hold = entry
            .anchor()
            .map_or(0, |anchor| self.scopes.count_up_to(anchor));
        most_scopes_it_can_hold < self.largest_size
    }
}
