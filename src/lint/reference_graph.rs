use std::hash::Hash;

use rustc_hash::{FxHashMap, FxHashSet};

pub struct ReferenceGraph<D, M> {
    reads: FxHashMap<D, Vec<D>>,
    readers: FxHashMap<D, Vec<D>>,
    homes: FxHashMap<D, M>,
}

impl<D, M> Default for ReferenceGraph<D, M> {
    fn default() -> Self {
        Self {
            reads: FxHashMap::default(),
            readers: FxHashMap::default(),
            homes: FxHashMap::default(),
        }
    }
}

impl<D: Clone + Eq + Hash, M: Eq> ReferenceGraph<D, M> {
    pub fn add(&mut self, definition: D, home: M, reads: Vec<D>) {
        for read in &reads {
            let readers = self.readers.entry(read.clone()).or_default();
            readers.push(definition.clone());
        }
        self.reads.insert(definition.clone(), reads);
        self.homes.insert(definition, home);
    }

    pub fn definitions(&self) -> impl Iterator<Item = &D> {
        self.reads.keys()
    }

    pub fn outside_readers(&self, definition: &D) -> impl Iterator<Item = &D> {
        let home = self.homes.get(definition);
        let readers = self.readers.get(definition).into_iter().flatten();
        readers.filter(move |reader| self.homes.get(*reader) != home)
    }

    pub fn reached_from(&self, roots: impl Iterator<Item = D>) -> FxHashSet<D> {
        let mut reached: FxHashSet<D> = FxHashSet::default();
        let mut waiting: Vec<D> = roots.collect();
        while let Some(definition) = waiting.pop() {
            if !reached.contains(&definition) {
                waiting.extend(self.reads.get(&definition).into_iter().flatten().cloned());
                reached.insert(definition);
            }
        }
        reached
    }

    pub fn readers_of(&self, definition: &D) -> Vec<D> {
        let mut seen: FxHashSet<D> = FxHashSet::from_iter([definition.clone()]);
        let direct = self.readers.get(definition).into_iter().flatten();
        direct
            .filter(|reader| seen.insert((*reader).clone()))
            .cloned()
            .collect()
    }
}
