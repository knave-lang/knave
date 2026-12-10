use std::cell::RefCell;
use std::hash::Hash;

use rustc_hash::FxHashMap;

pub struct Memo<K, V> {
    known: RefCell<FxHashMap<K, V>>,
}

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Self {
            known: RefCell::default(),
        }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> Memo<K, V> {
    pub fn get_or_insert_with(&self, key: &K, value_of: impl FnOnce() -> V) -> V {
        if let Some(known) = self.known.borrow().get(key) {
            return known.clone();
        }
        let value = value_of();
        self.known.borrow_mut().insert(key.clone(), value.clone());
        value
    }
}
