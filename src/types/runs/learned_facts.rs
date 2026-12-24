use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::settled_read::SettledRead;

#[derive(Clone, Default)]
pub struct LearnedFacts {
    vector_bases: FxHashSet<Span>,
    shared_fields: FxHashSet<Rc<str>>,
    settled_reads: Rc<FxHashMap<Span, SettledRead>>,
}

impl LearnedFacts {
    pub fn or_from_nothing<Checked>(
        &self,
        run: impl Fn(&Self) -> Result<Checked, Diagnostics>,
    ) -> Result<Checked, Diagnostics> {
        run(self).or_else(|refused| {
            if self.is_empty() {
                Err(refused)
            } else {
                run(&Self::default())
            }
        })
    }

    fn is_empty(&self) -> bool {
        self.vector_bases.is_empty()
            && self.shared_fields.is_empty()
            && self.settled_reads.is_empty()
    }

    pub(in crate::types) fn vector_bases(&self) -> &FxHashSet<Span> {
        &self.vector_bases
    }

    pub(in crate::types) fn shared_fields(&self) -> &FxHashSet<Rc<str>> {
        &self.shared_fields
    }

    pub(in crate::types) fn settled_reads(&self) -> &Rc<FxHashMap<Span, SettledRead>> {
        &self.settled_reads
    }

    pub(in crate::types) fn add_vector_bases(&mut self, found: FxHashSet<Span>) {
        self.vector_bases.extend(found);
    }

    pub(in crate::types) fn add_shared_fields(&mut self, fields: FxHashSet<Rc<str>>) {
        self.shared_fields.extend(fields);
    }

    pub(in crate::types) fn settle_reads(&mut self, reads: FxHashMap<Span, SettledRead>) {
        self.settled_reads = Rc::new(reads);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::LearnedFacts;
    use crate::core::BindingId;
    use crate::diagnostic::Diagnostics;
    use crate::source::{SourceId, Span};
    use crate::types::settled_read::SettledRead;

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
    fn a_refused_run_from_a_shared_field_starts_again() {
        let mut learned = LearnedFacts::default();
        learned.add_shared_fields([Rc::from("name")].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }

    #[test]
    fn a_refused_run_from_a_settled_read_starts_again() {
        let mut learned = LearnedFacts::default();
        let owner = SettledRead::Owner(BindingId::from_index(0));
        learned.settle_reads([(RefusedRuns::site(), owner)].into_iter().collect());
        assert_eq!(RefusedRuns::started_from(&learned), 2);
    }
}
