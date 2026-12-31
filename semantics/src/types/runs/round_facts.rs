use std::rc::Rc;

use super::check_work::CheckWork;
use super::learned_facts::LearnedFacts;
use crate::types::bounds::ImplBoundSeeds;
use crate::types::check_round::{EndedRound, ReadGrowth, RoundGrowth};
use crate::types::field_copies::CopyPlan;
use crate::types::program::DefinitionGraph;

#[derive(Default)]
pub(in crate::types) struct RoundFacts {
    learned: LearnedFacts,
    seeds: ImplBoundSeeds,
    checking: CheckWork,
    copies: Rc<CopyPlan>,
}

impl RoundFacts {
    pub(in crate::types) fn starting_from(learned: LearnedFacts, copies: Rc<CopyPlan>) -> Self {
        Self {
            learned,
            copies,
            ..Self::default()
        }
    }

    pub(in crate::types) fn learned(&self) -> &LearnedFacts {
        &self.learned
    }

    pub(super) fn find_unreached_once(&mut self, round: &EndedRound, graph: &DefinitionGraph) {
        if let Some(typed) = round.typed() {
            self.learned.unreached_mut().find_once_in(typed, graph);
        }
    }

    pub(in crate::types) fn seeds(&self) -> &ImplBoundSeeds {
        &self.seeds
    }

    pub(in crate::types) fn copies(&self) -> &Rc<CopyPlan> {
        &self.copies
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
            RoundGrowth::VectorBases(found) => self.learned.sites_mut().add_vector_bases(found),
            RoundGrowth::Reads(growth, verdict) => {
                self.learned.sites_mut().judge_private_reads(verdict);
                self.grow_reads(growth);
            }
        }
    }

    fn grow_reads(&mut self, growth: ReadGrowth) {
        match growth {
            ReadGrowth::Settled(reads) => self.learned.sites_mut().settle_reads(reads),
            ReadGrowth::Copies(plan) => self.copies = plan,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::RoundFacts;
    use crate::source::{SourceId, Span};
    use crate::types::check_round::RoundGrowth;
    use crate::types::runs::CheckWork;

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
        assert!(
            facts
                .learned()
                .sites()
                .vector_bases()
                .contains(&RoundFactsFixture::base())
        );
    }

    #[test]
    fn the_work_of_a_round_carries_into_the_next() {
        let mut facts = RoundFacts::default();
        let checking = CheckWork {
            inferred_expressions: 3,
            type_text_walks: 2,
            ..CheckWork::default()
        };
        facts.grow(RoundGrowth::VectorBases(FxHashSet::default()), checking);
        assert_eq!(facts.checking().inferred_expressions, 3);
        assert_eq!(facts.checking().type_text_walks, 2);
    }
}
