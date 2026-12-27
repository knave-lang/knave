use std::cell::RefCell;
use std::ptr;

use rustc_hash::FxHashMap;

use super::item_reads::ItemReads;
use super::known_closure::KnownClosure;
use super::lifetime_sharing::LifetimeSharing;
use crate::types::TypedLambda;

#[derive(Default)]
pub struct RememberedReads {
    reads: RefCell<FxHashMap<(*const TypedLambda, LifetimeSharing), ItemReads>>,
}

impl RememberedReads {
    pub fn of(&self, closure: KnownClosure<'_>, read: impl FnOnce() -> ItemReads) -> ItemReads {
        let key = (ptr::from_ref(closure.lambda()), closure.sharing());
        if let Some(known) = self.reads.borrow().get(&key) {
            return known.clone();
        }
        let reads = read();
        self.reads.borrow_mut().insert(key, reads.clone());
        reads
    }
}

#[cfg(test)]
mod tests {
    use super::RememberedReads;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::closures_by_name::ClosuresByName;
    use crate::ownership::loans::item_reads::ItemReads;
    use crate::ownership::loans::known_closure::KnownClosure;

    struct ChainFixture {
        source: LambdaSource,
    }

    impl ChainFixture {
        const LINKS: usize = 10;

        fn new() -> Self {
            let links: String = (0..Self::LINKS)
                .map(|link| format!("  (local link-{link} (fn (x) (+ x 1)))\n"))
                .collect();
            Self {
                source: LambdaSource::new(&format!("(defn main ()\n{links}  (println 1))")),
            }
        }

        fn link(&self, link: usize) -> KnownClosure<'_> {
            let value = self.source.bound(&format!("link-{link}"));
            ClosuresByName::default()
                .closures_of(value)
                .expect("a link is bound to a closure")[0]
        }

        fn reads_after(
            &self,
            link: usize,
            known: &RememberedReads,
            walked: &mut usize,
        ) -> ItemReads {
            known.of(self.link(link), || {
                *walked += 1;
                (link + 1..Self::LINKS)
                    .take(1)
                    .flat_map(|next| [next, next])
                    .map(|next| self.reads_after(next, known, walked))
                    .fold(ItemReads::whole(), ItemReads::merged)
            })
        }
    }

    #[test]
    fn a_chain_of_closures_that_each_read_the_next_twice_walks_each_once() {
        let mut walked = 0;
        ChainFixture::new().reads_after(0, &RememberedReads::default(), &mut walked);
        assert_eq!(walked, ChainFixture::LINKS);
    }
}
