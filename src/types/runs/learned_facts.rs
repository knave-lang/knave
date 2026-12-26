use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::pinning::KnownUnreached;
use crate::types::settled_read::SettledRead;

#[derive(Clone, Default)]
pub struct LearnedFacts {
    vector_bases: FxHashSet<Span>,
    settled_reads: Rc<FxHashMap<Span, SettledRead>>,
    unreached: KnownUnreached,
}

impl LearnedFacts {
    pub fn with_every_function_reached() -> Self {
        Self {
            unreached: KnownUnreached::no_function(),
            ..Self::default()
        }
    }

    pub fn or_from_nothing<Checked>(
        &self,
        run: impl Fn(&Self) -> Result<Checked, Diagnostics>,
    ) -> Result<Checked, Diagnostics> {
        run(self).or_else(|refused| {
            if self.is_empty() {
                Err(refused)
            } else {
                run(&self.of_the_program())
            }
        })
    }

    fn of_the_program(&self) -> Self {
        Self {
            unreached: self.unreached.clone(),
            ..Self::default()
        }
    }

    fn is_empty(&self) -> bool {
        self.vector_bases.is_empty() && self.settled_reads.is_empty()
    }

    pub(in crate::types) fn vector_bases(&self) -> &FxHashSet<Span> {
        &self.vector_bases
    }

    pub(in crate::types) fn settled_reads(&self) -> &Rc<FxHashMap<Span, SettledRead>> {
        &self.settled_reads
    }

    pub(in crate::types) fn unreached(&self) -> &KnownUnreached {
        &self.unreached
    }

    pub(in crate::types) fn add_vector_bases(&mut self, found: FxHashSet<Span>) {
        self.vector_bases.extend(found);
    }

    pub(in crate::types) fn settle_reads(&mut self, reads: FxHashMap<Span, SettledRead>) {
        self.settled_reads = Rc::new(reads);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::LearnedFacts;
    use crate::core::BindingId;
    use crate::diagnostic::Diagnostics;
    use crate::source::{SourceId, Span};
    use crate::types::settled_read::{PinnedStruct, SettledRead};

    struct RefusedRuns;

    impl RefusedRuns {
        fn site() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn started_from(learned: &LearnedFacts) -> usize {
            let started = Cell::new(0);
            let refused = learned.or_from_nothing(|_| {
                started.set(started.get() + 1);
                Err::<(), _>(Diagnostics::default())
            });
            assert!(refused.is_err());
            started.get()
        }
    }

    #[test]
    fn a_refused_run_from_nothing_starts_once() {
        assert_eq!(RefusedRuns::started_from(&LearnedFacts::default()), 1);
    }

    #[test]
    fn a_refused_run_from_a_vector_base_starts_again() {
        let mut learned = LearnedFacts::default();
        learned.add_vector_bases([RefusedRuns::site()].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }

    #[test]
    fn a_refused_run_from_a_settled_read_starts_again() {
        let mut learned = LearnedFacts::default();
        let owner = SettledRead::Owner(PinnedStruct::by_value(BindingId::from_index(0)));
        learned.settle_reads([(RefusedRuns::site(), owner)].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }

    #[test]
    fn a_run_from_nothing_still_knows_the_unreached_functions() {
        let mut learned = LearnedFacts::with_every_function_reached();
        learned.add_vector_bases([RefusedRuns::site()].into_iter().collect());
        let started_with = RefCell::new(Vec::new());
        let refused = learned.or_from_nothing(|learned| {
            started_with
                .borrow_mut()
                .push(learned.unreached().functions());
            Err::<(), _>(Diagnostics::default())
        });
        assert!(refused.is_err());
        let started_with = started_with.into_inner();
        assert!(Rc::ptr_eq(&started_with[0], &started_with[1]));
    }
}
