use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::source::Span;
use crate::types::bounds::ImplBoundSeeds;
use crate::types::check_round::RoundGrowth;
use crate::types::settled_read::SettledRead;
use crate::types::typed::CheckWork;

#[derive(Default)]
pub(in crate::types) struct RoundFacts {
    vector_bases: FxHashSet<Span>,
    seeds: ImplBoundSeeds,
    checking: CheckWork,
    shared_fields: FxHashSet<Rc<str>>,
    settled_reads: Rc<FxHashMap<Span, SettledRead>>,
}

impl RoundFacts {
    pub(in crate::types) fn vector_bases(&self) -> &FxHashSet<Span> {
        &self.vector_bases
    }

    pub(in crate::types) fn seeds(&self) -> &ImplBoundSeeds {
        &self.seeds
    }

    pub(in crate::types) fn shared_fields(&self) -> &FxHashSet<Rc<str>> {
        &self.shared_fields
    }

    pub(in crate::types) fn settled_reads(&self) -> &Rc<FxHashMap<Span, SettledRead>> {
        &self.settled_reads
    }

    pub(in crate::types) fn checking(&self) -> CheckWork {
        self.checking
    }

    pub(in crate::types) fn grow(&mut self, growth: RoundGrowth, checking: CheckWork) {
        self.checking = checking;
        match growth {
            RoundGrowth::ImplBounds(seeds) => {
                debug_assert!(
                    seeds.strictly_extends(&self.seeds),
                    "each rerun adds a bound"
                );
                self.seeds = seeds;
            }
            RoundGrowth::VectorBases(found) => self.vector_bases.extend(found),
            RoundGrowth::SharedFields(fields) => self.shared_fields.extend(fields),
            RoundGrowth::SettledReads(reads) => self.settled_reads = Rc::new(reads),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::RoundFacts;
    use crate::source::{SourceId, Span};
    use crate::types::check_round::RoundGrowth;
    use crate::types::typed::CheckWork;

    struct RoundFactsFixture;

    impl RoundFactsFixture {
        fn base() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn grown_by_a_vector_base() -> RoundFacts {
            let mut facts = RoundFacts::default();
            let found: FxHashSet<Span> = [Self::base()].into_iter().collect();
            facts.grow(RoundGrowth::VectorBases(found), CheckWork::default());
            facts
        }
    }

    #[test]
    fn a_found_vector_base_joins_the_next_round() {
        let facts = RoundFactsFixture::grown_by_a_vector_base();
        assert!(facts.vector_bases().contains(&RoundFactsFixture::base()));
    }
}
