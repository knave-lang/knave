use std::ops::Range;

use super::entry_anchor::EntryAnchor;
use super::largest_search::LargestSearch;
use super::name_entry::NameEntry;
use super::phase::Phase;
use super::{Scope, ScopeSet};
use crate::core::BindingId;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct NameEntries {
    plain_sorted_by_anchor: Vec<NameEntry>,
    sharing_sorted_by_anchor: Vec<NameEntry>,
}

impl NameEntries {
    const SHORT_LIST_LENGTH: usize = 16;

    #[cfg(test)]
    pub(super) const LONG_LIST_LENGTH: usize = Self::SHORT_LIST_LENGTH + 4;

    pub(super) fn bind(
        &mut self,
        scopes: &ScopeSet,
        binding: BindingId,
        phase: Phase,
    ) -> Result<(), BindingId> {
        if !self.is_plain_search(scopes) {
            return self.bind_sharing(scopes, binding, phase);
        }
        let anchored_end = self.anchored_end(scopes.largest());
        match self.entry_with_scopes(anchored_end, scopes) {
            Some(existing) => Self::existing(existing, binding),
            None => {
                let entry = NameEntry::new(scopes.clone(), binding, phase);
                self.plain_sorted_by_anchor.insert(anchored_end, entry);
                Ok(())
            }
        }
    }

    fn existing(existing: &NameEntry, binding: BindingId) -> Result<(), BindingId> {
        if existing.binding() == binding {
            Ok(())
        } else {
            Err(existing.binding())
        }
    }

    #[inline(never)]
    fn bind_sharing(
        &mut self,
        scopes: &ScopeSet,
        binding: BindingId,
        phase: Phase,
    ) -> Result<(), BindingId> {
        if let Some(existing) = self.entry_with_same_scopes(scopes) {
            return Self::existing(existing, binding);
        }
        let entry = NameEntry::new(scopes.clone(), binding, phase);
        let sorted = if scopes.is_plain() {
            &mut self.plain_sorted_by_anchor
        } else {
            &mut self.sharing_sorted_by_anchor
        };
        let anchor = entry.anchor();
        let end = sorted.partition_point(|held| held.anchor() <= anchor);
        sorted.insert(end, entry);
        Ok(())
    }

    fn entry_with_same_scopes(&self, scopes: &ScopeSet) -> Option<&NameEntry> {
        let anchor = scopes.largest();
        let plain = Self::with_anchor(&self.plain_sorted_by_anchor, anchor);
        let sharing = Self::with_anchor(&self.sharing_sorted_by_anchor, anchor);
        plain
            .iter()
            .chain(sharing)
            .find(|entry| entry.scopes() == scopes)
    }

    fn anchored_end(&self, anchor: Option<Scope>) -> usize {
        self.plain_sorted_by_anchor
            .partition_point(|entry| entry.anchor() <= anchor)
    }

    fn entry_with_scopes(&self, anchored_end: usize, scopes: &ScopeSet) -> Option<&NameEntry> {
        let anchor = scopes.largest();
        self.plain_sorted_by_anchor[..anchored_end]
            .iter()
            .rev()
            .take_while(|entry| entry.anchor() == anchor)
            .find(|entry| entry.scopes() == scopes)
    }

    pub(super) fn visit_largest_candidates<'entries>(
        &'entries self,
        scopes: &ScopeSet,
        phase: Phase,
        mut visit: impl FnMut(&'entries NameEntry),
    ) {
        if self.is_plain_search(scopes) {
            self.visit_plain_visible(scopes, phase, visit);
            return;
        }
        let mut search = LargestSearch::new(scopes, phase);
        search.search(&self.plain_sorted_by_anchor, &mut visit);
        search.search(&self.sharing_sorted_by_anchor, &mut visit);
    }

    pub(super) fn visit_visible<'entries>(
        &'entries self,
        scopes: &ScopeSet,
        phase: Phase,
        visit: impl FnMut(&'entries NameEntry),
    ) {
        if self.is_plain_search(scopes) {
            self.visit_plain_visible(scopes, phase, visit);
        } else {
            self.visit_visible_sharing(scopes, phase, visit);
        }
    }

    fn is_plain_search(&self, scopes: &ScopeSet) -> bool {
        self.sharing_sorted_by_anchor.is_empty() && scopes.is_plain()
    }

    fn visit_plain_visible<'entries>(
        &'entries self,
        scopes: &ScopeSet,
        phase: Phase,
        mut visit: impl FnMut(&'entries NameEntry),
    ) {
        let mut visit_if_visible = |entry: &'entries NameEntry| {
            if entry.is_visible_from_plain_scopes(scopes, phase) {
                visit(entry);
            }
        };
        if self.is_shorter_than_an_anchor_search(scopes) {
            self.plain_sorted_by_anchor
                .iter()
                .for_each(visit_if_visible);
            return;
        }
        for anchor in EntryAnchor::plain_anchors_of(scopes) {
            self.anchored(anchor).iter().for_each(&mut visit_if_visible);
        }
    }

    #[inline(never)]
    fn visit_visible_sharing<'entries>(
        &'entries self,
        scopes: &ScopeSet,
        phase: Phase,
        visit: impl FnMut(&'entries NameEntry),
    ) {
        self.all()
            .filter(|entry| entry.is_visible_from_scopes(scopes, phase))
            .for_each(visit);
    }

    pub(super) fn forget(&mut self, forgotten: &impl Fn(BindingId) -> bool) {
        self.plain_sorted_by_anchor
            .retain(|entry| !forgotten(entry.binding()));
        self.sharing_sorted_by_anchor
            .retain(|entry| !forgotten(entry.binding()));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.plain_sorted_by_anchor.is_empty() && self.sharing_sorted_by_anchor.is_empty()
    }

    pub(super) fn anchored_groups(&self) -> impl Iterator<Item = (EntryAnchor, NameEntries)> {
        let plain = self
            .plain_sorted_by_anchor
            .chunk_by(|left, right| left.anchor() == right.anchor())
            .map(|group| {
                let entries = Self {
                    plain_sorted_by_anchor: group.to_vec(),
                    sharing_sorted_by_anchor: Vec::new(),
                };
                (EntryAnchor::Plain(group[0].anchor()), entries)
            });
        let sharing = (!self.sharing_sorted_by_anchor.is_empty()).then(|| {
            let entries = Self {
                plain_sorted_by_anchor: Vec::new(),
                sharing_sorted_by_anchor: self.sharing_sorted_by_anchor.clone(),
            };
            (EntryAnchor::Sharing, entries)
        });
        plain.chain(sharing)
    }

    pub(super) fn is_within(&self, scopes: &Range<Scope>) -> bool {
        self.all()
            .all(|entry| entry.scopes().iter().any(|scope| scopes.contains(&scope)))
    }

    #[cfg(test)]
    pub(super) fn holds(&self, binding: BindingId) -> bool {
        self.all().any(|entry| entry.binding() == binding)
    }

    fn all(&self) -> impl Iterator<Item = &NameEntry> {
        self.plain_sorted_by_anchor
            .iter()
            .chain(&self.sharing_sorted_by_anchor)
    }

    fn is_shorter_than_an_anchor_search(&self, scopes: &ScopeSet) -> bool {
        self.plain_sorted_by_anchor.len() <= scopes.len().max(Self::SHORT_LIST_LENGTH)
    }

    fn anchored(&self, anchor: Option<Scope>) -> &[NameEntry] {
        Self::with_anchor(&self.plain_sorted_by_anchor, anchor)
    }

    fn with_anchor(sorted: &[NameEntry], anchor: Option<Scope>) -> &[NameEntry] {
        let start = sorted.partition_point(|entry| entry.anchor() < anchor);
        let length = sorted[start..].partition_point(|entry| entry.anchor() == anchor);
        &sorted[start..start + length]
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::NameEntries;
    use crate::core::BindingId;
    use crate::scope::entry_anchor::EntryAnchor;
    use crate::scope::name_entry::NameEntry;
    use crate::scope::{Phase, Scope, ScopeChain, ScopeKind, ScopeSet, Scopes};

    pub(in crate::scope) struct NameEntriesFixture {
        entries: NameEntries,
        scopes: Vec<Scope>,
        bound: Vec<(Vec<Scope>, BindingId)>,
    }

    impl NameEntriesFixture {
        pub(in crate::scope) const SCOPE_COUNT: usize = 5;

        fn bound_under_subsets(count: usize) -> Self {
            let mut supply = Scopes::default();
            let scopes: Vec<Scope> = (0..Self::SCOPE_COUNT)
                .map(|_| supply.fresh(ScopeKind::Local))
                .collect();
            let mut fixture = Self {
                entries: NameEntries::default(),
                scopes,
                bound: Vec::new(),
            };
            (0..count).for_each(|index| fixture.bind_subset(index));
            fixture
        }

        fn bind_subset(&mut self, index: usize) {
            let subset = Self::subset(&self.scopes, index);
            let binding = BindingId::from_index(index as u32);
            self.entries
                .bind(&ScopeSet::of(&subset), binding, Phase::Runtime)
                .expect("each subset is bound once");
            self.bound.push((subset, binding));
        }

        pub(in crate::scope) fn subset(scopes: &[Scope], index: usize) -> Vec<Scope> {
            scopes
                .iter()
                .enumerate()
                .filter(|(position, _)| index & (1 << position) != 0)
                .map(|(_, scope)| *scope)
                .collect()
        }

        pub(in crate::scope) fn last_bound_subset(scopes: &[Scope]) -> Vec<Scope> {
            Self::subset(scopes, NameEntries::LONG_LIST_LENGTH - 1)
        }

        fn reference(&self) -> Vec<Scope> {
            Self::last_bound_subset(&self.scopes)
        }

        fn visible(&self, reference: &[Scope]) -> Vec<BindingId> {
            let mut visible = Vec::new();
            self.entries
                .visit_visible(&ScopeSet::of(reference), Phase::Runtime, |entry| {
                    visible.push(entry.binding());
                });
            visible.sort();
            visible
        }

        fn scanned(&self, reference: &[Scope]) -> Vec<BindingId> {
            self.bound
                .iter()
                .filter(|(subset, _)| subset.iter().all(|scope| reference.contains(scope)))
                .map(|(_, binding)| *binding)
                .collect()
        }
    }

    struct ChainFixture {
        entries: NameEntries,
        supply: Scopes,
        chain: ScopeChain,
    }

    impl ChainFixture {
        const REBINDINGS: u32 = 8;

        fn rebound_down_a_shared_chain() -> Self {
            let mut fixture = Self {
                entries: NameEntries::default(),
                supply: Scopes::default(),
                chain: ScopeChain::default(),
            };
            (0..ScopeSet::SHORTEST_SHARED_PREFIX).for_each(|_| fixture.lengthen());
            (0..Self::REBINDINGS).for_each(|index| fixture.rebind(BindingId::from_index(index)));
            fixture
        }

        fn lengthen(&mut self) {
            self.chain.push(self.supply.fresh(ScopeKind::Local));
        }

        fn rebind(&mut self, binding: BindingId) {
            self.lengthen();
            self.entries
                .bind(&self.chain_scopes(), binding, Phase::Runtime)
                .expect("each prefix is bound once");
        }

        fn chain_scopes(&self) -> ScopeSet {
            let mut scopes = ScopeSet::default();
            scopes.add_prefix(&self.chain.prefix().expect("the chain holds scopes"));
            scopes
        }

        fn chain_scopes_with(&mut self, extra: Scope) -> ScopeSet {
            let mut scopes = self.chain_scopes();
            scopes.add(extra);
            scopes
        }

        fn largest_candidates(&self, scopes: &ScopeSet) -> Vec<BindingId> {
            let mut visited = Vec::new();
            self.entries
                .visit_largest_candidates(scopes, Phase::Runtime, |entry: &NameEntry| {
                    visited.push(entry.binding());
                });
            visited.sort();
            visited
        }
    }

    #[test]
    fn a_lookup_down_a_rebound_chain_visits_only_the_newest_binding() {
        let fixture = ChainFixture::rebound_down_a_shared_chain();
        let newest = BindingId::from_index(ChainFixture::REBINDINGS - 1);
        assert_eq!(
            fixture.largest_candidates(&fixture.chain_scopes()),
            [newest]
        );
    }

    #[test]
    fn a_lookup_visits_both_bindings_tied_for_the_largest() {
        let mut fixture = ChainFixture::rebound_down_a_shared_chain();
        let (left, right) = (
            fixture.supply.fresh(ScopeKind::Local),
            fixture.supply.fresh(ScopeKind::Local),
        );
        let tied =
            [ChainFixture::REBINDINGS, ChainFixture::REBINDINGS + 1].map(BindingId::from_index);
        for (scope, binding) in [left, right].into_iter().zip(tied) {
            let scopes = fixture.chain_scopes_with(scope);
            fixture
                .entries
                .bind(&scopes, binding, Phase::Runtime)
                .expect("each set is bound once");
        }
        let mut reference = fixture.chain_scopes_with(left);
        reference.add(right);
        assert_eq!(fixture.largest_candidates(&reference), tied);
    }

    #[test]
    fn a_lookup_skips_a_newer_binding_it_cannot_see() {
        let mut fixture = ChainFixture::rebound_down_a_shared_chain();
        let reference = fixture.chain_scopes();
        fixture.rebind(BindingId::from_index(ChainFixture::REBINDINGS));
        let newest_seen = BindingId::from_index(ChainFixture::REBINDINGS - 1);
        assert_eq!(fixture.largest_candidates(&reference), [newest_seen]);
    }

    #[test]
    fn each_anchored_group_holds_only_entries_of_its_anchor() {
        let fixture = NameEntriesFixture::bound_under_subsets(NameEntriesFixture::SCOPE_COUNT);
        for (anchor, group) in fixture.entries.anchored_groups() {
            let anchors = group
                .plain_sorted_by_anchor
                .iter()
                .map(|entry| entry.anchor());
            assert!(anchors.map(EntryAnchor::Plain).all(|held| held == anchor));
        }
    }

    #[test]
    fn each_anchored_group_decodes_as_the_entries_it_holds() {
        let fixture = NameEntriesFixture::bound_under_subsets(NameEntriesFixture::SCOPE_COUNT);
        for (_, group) in fixture.entries.anchored_groups() {
            let bytes = postcard::to_allocvec(&group).expect("the group saves");
            let decoded: NameEntries = postcard::from_bytes(&bytes).expect("the group loads");
            let held: Vec<BindingId> = group.all().map(|entry| entry.binding()).collect();
            let read: Vec<BindingId> = decoded.all().map(|entry| entry.binding()).collect();
            assert_eq!(read, held);
        }
    }

    #[test]
    fn a_long_binding_list_finds_what_a_full_scan_finds() {
        let fixture = NameEntriesFixture::bound_under_subsets(NameEntries::LONG_LIST_LENGTH);
        let reference = fixture.reference();
        assert_eq!(fixture.visible(&reference), fixture.scanned(&reference));
    }
}
