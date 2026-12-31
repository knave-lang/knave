use std::cell::RefCell;
use std::hash::Hash;

use rustc_hash::FxHashMap;

pub(in crate::emit::template) struct Memo<K, V> {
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::Memo;

    #[test]
    fn computes_the_value_of_a_key_once() {
        let memo = Memo::default();
        let computations = Cell::new(0);
        let length_of = |text: &'static str| {
            memo.get_or_insert_with(&text, || {
                computations.set(computations.get() + 1);
                text.len()
            })
        };

        assert_eq!([length_of("pear"), length_of("pear")], [4, 4]);
        assert_eq!(computations.get(), 1);
        assert_eq!(length_of("fig"), 3);
        assert_eq!(computations.get(), 2);
    }
}
