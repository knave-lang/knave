use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub struct ReadSources {
    sources: FxHashMap<BindingId, BTreeSet<BindingId>>,
}

impl ReadSources {
    pub fn add(&mut self, local: BindingId, read: BTreeSet<BindingId>) {
        self.sources.entry(local).or_default().extend(read);
    }

    pub fn behind(&self, local: BindingId) -> BTreeSet<BindingId> {
        let mut found = BTreeSet::new();
        let mut pending = vec![local];
        while let Some(reader) = pending.pop() {
            let read = self.sources.get(&reader).into_iter().flatten().copied();
            pending.extend(read.filter(|source| found.insert(*source)));
        }
        found.remove(&local);
        found
    }
}
