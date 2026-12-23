use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use super::copy_site::CopySite;

type TakenCopies = Vec<Option<CopyKey>>;

#[derive(Clone, Default)]
pub(in crate::types) struct SiteCopies {
    by_site: FxHashMap<CopySite, TakenCopies>,
}

impl SiteCopies {
    pub(super) fn record(&mut self, site: CopySite, copy: Option<CopyKey>) {
        self.by_site.entry(site).or_default().push(copy);
    }

    pub(super) fn taken_at(&self, site: &CopySite, reading: usize) -> Option<&CopyKey> {
        self.by_site.get(site)?.get(reading)?.as_ref()
    }

    pub(super) fn keys(&self) -> FxHashSet<&CopyKey> {
        self.taken().map(|(_, _, key)| key).collect()
    }

    pub(super) fn calls(&self, caller: &CopyKey, called: &CopyKey) -> bool {
        (self.taken()).any(|(site, _, key)| site.caller.as_ref() == Some(caller) && key == called)
    }

    pub(super) fn extends(&self, known: &Self) -> bool {
        (self.taken()).any(|(site, reading, _)| known.taken_at(site, reading).is_none())
    }

    pub(super) fn joined(mut self, known: &Self) -> Self {
        for (site, copies) in &known.by_site {
            let taken = self.by_site.entry(site.clone()).or_default();
            Self::join(taken, copies);
        }
        self
    }

    fn join(taken: &mut TakenCopies, known: &[Option<CopyKey>]) {
        taken.resize(taken.len().max(known.len()), None);
        for (copy, known) in taken.iter_mut().zip(known) {
            if known.is_some() {
                copy.clone_from(known);
            }
        }
    }

    fn taken(&self) -> impl Iterator<Item = (&CopySite, usize, &CopyKey)> {
        self.by_site.iter().flat_map(|(site, copies)| {
            (copies.iter().enumerate())
                .filter_map(move |(reading, copy)| Some((site, reading, copy.as_ref()?)))
        })
    }
}
