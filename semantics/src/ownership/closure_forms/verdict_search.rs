use super::borrow_verdicts::BorrowVerdicts;
use super::judgement::Judgement;
use super::searched_borrow::SearchedBorrow;
use super::sought_borrow::SoughtBorrow;

pub(super) trait VerdictSearch<'e> {
    fn judged(&mut self, borrow: SearchedBorrow<'e>) -> Judgement;

    fn verdicts(&mut self) -> &mut BorrowVerdicts<'e>;

    fn presumes_short(&self, repeated: SoughtBorrow) -> bool;

    fn verdict(&mut self, borrow: SearchedBorrow<'e>) -> bool {
        if let Some(is_short) = self.verdicts().known(borrow) {
            return is_short;
        }
        if self.verdicts().is_open(borrow) {
            self.verdicts().join_cycle_of(borrow);
            return self.presumes_short(borrow.sought);
        }
        self.searched(borrow)
    }

    fn searched(&mut self, borrow: SearchedBorrow<'e>) -> bool {
        self.verdicts().open(borrow);
        let is_short = self.judged(borrow).is_short;
        match self.verdicts().close_cycle_of(borrow) {
            Some(members) if members.len() > 1 => self.settle(members),
            Some(_) if is_short => self.verdicts().mark_short(borrow),
            Some(_) => self.verdicts().mark_long(borrow),
            None => {}
        }
        self.verdicts().known(borrow).unwrap_or(is_short)
    }

    fn settle(&mut self, members: Vec<SearchedBorrow<'e>>) {
        let mut unproven = members;
        loop {
            self.mark_whether_only_short_ones_lend(&unproven);
            let long = self.marked_long(&unproven);
            self.mark_judged_short(&long);
            unproven = self.marked_long(&long);
            if unproven.len() == long.len() {
                return;
            }
        }
    }

    fn mark_whether_only_short_ones_lend(&mut self, members: &[SearchedBorrow<'e>]) {
        for member in members {
            self.verdicts().mark_short(*member);
        }
        while self.rejects_one_with_a_long_lender(members) {}
    }

    fn rejects_one_with_a_long_lender(&mut self, members: &[SearchedBorrow<'e>]) -> bool {
        let mut has_rejected = false;
        for member in members.iter().rev() {
            let is_marked_short = self.verdicts().known(*member) == Some(true);
            if is_marked_short && !self.judged(*member).lends_only_short {
                self.verdicts().mark_long(*member);
                has_rejected = true;
            }
        }
        has_rejected
    }

    fn mark_judged_short(&mut self, members: &[SearchedBorrow<'e>]) {
        for member in members {
            if self.judged(*member).is_short {
                self.verdicts().mark_short(*member);
            }
        }
    }

    fn marked_long(&mut self, members: &[SearchedBorrow<'e>]) -> Vec<SearchedBorrow<'e>> {
        (members.iter().copied())
            .filter(|member| self.verdicts().known(*member) == Some(false))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::*;
    use crate::core::BindingId;
    use crate::ownership::closure_forms::borrow_site::BorrowSite;
    use crate::ownership::closure_forms::found_borrow::FoundBorrow;
    use crate::ownership::closure_forms::passage::Passage;
    use crate::ownership::closure_forms::shortness_decision::ShortnessDecision;

    #[derive(Default)]
    struct LocalGraph {
        lenders: FxHashMap<SearchedBorrow<'static>, Vec<SearchedBorrow<'static>>>,
        verdicts: BorrowVerdicts<'static>,
        judgements: usize,
    }

    impl LocalGraph {
        const SHORT: u32 = 0;
        const LONG: u32 = 1;

        fn whole(local: u32) -> SearchedBorrow<'static> {
            SearchedBorrow {
                site: BorrowSite::Local(BindingId::from_index(local)),
                sought: SoughtBorrow::OUTERMOST,
            }
        }

        fn part(local: u32) -> SearchedBorrow<'static> {
            let whole = Self::whole(local);
            let sought = (whole.sought).passed_at(whole.sought.depth(), Passage::Possible);
            SearchedBorrow { sought, ..whole }
        }

        fn lending(
            mut self,
            borrow: SearchedBorrow<'static>,
            lenders: &[SearchedBorrow<'static>],
        ) -> Self {
            self.lenders.insert(borrow, lenders.to_vec());
            self
        }

        fn chain_of_repeated_lenders(length: u32) -> Self {
            let first = Self::LONG + 1;
            (first..first + length).fold(Self::default(), |graph, local| {
                let next = Self::whole(local + 1);
                graph.lending(Self::whole(local), &[next, next])
            })
        }
    }

    impl VerdictSearch<'static> for LocalGraph {
        fn judged(&mut self, borrow: SearchedBorrow<'static>) -> Judgement {
            self.judgements += 1;
            let Some(lenders) = self.lenders.get(&borrow).cloned() else {
                return Judgement::from(borrow == Self::whole(Self::SHORT));
            };
            let found: Vec<FoundBorrow> = (lenders.into_iter())
                .map(|lender| FoundBorrow {
                    passage: Passage::Certain,
                    judgement: Judgement::from(self.verdict(lender)),
                })
                .collect();
            ShortnessDecision::among(found).judgement(borrow.sought)
        }

        fn verdicts(&mut self) -> &mut BorrowVerdicts<'static> {
            &mut self.verdicts
        }

        fn presumes_short(&self, repeated: SoughtBorrow) -> bool {
            repeated.is_in_a_part()
        }
    }

    const SHORT: SearchedBorrow = SearchedBorrow {
        site: BorrowSite::Local(BindingId::from_index(LocalGraph::SHORT)),
        sought: SoughtBorrow::OUTERMOST,
    };
    const LONG: SearchedBorrow = SearchedBorrow {
        site: BorrowSite::Local(BindingId::from_index(LocalGraph::LONG)),
        sought: SoughtBorrow::OUTERMOST,
    };

    #[test]
    fn a_chain_of_repeated_lenders_is_judged_once_per_link() {
        for length in [20, 40, 80] {
            let mut graph = LocalGraph::chain_of_repeated_lenders(length);
            graph.verdict(LocalGraph::whole(LocalGraph::LONG + 1));
            assert_eq!(graph.judgements, length as usize + 1);
        }
    }

    #[test]
    fn wholes_in_a_cycle_are_short_whichever_is_asked_first() {
        let (left, right) = (LocalGraph::whole(2), LocalGraph::whole(3));
        for order in [[left, right], [right, left]] {
            let mut graph = LocalGraph::default()
                .lending(left, &[SHORT, right])
                .lending(right, &[LONG, left]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [true, true]);
        }
    }

    #[test]
    fn a_part_that_only_repeats_itself_and_a_short_borrow_is_short() {
        let (left, right) = (LocalGraph::part(2), LocalGraph::part(3));
        for order in [[left, right], [right, left]] {
            let mut graph = LocalGraph::default()
                .lending(left, &[SHORT, right])
                .lending(right, &[left]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [true, true]);
        }
    }

    #[test]
    fn a_part_and_a_whole_that_lend_each_other_are_long_whichever_is_asked_first() {
        let (part, whole) = (LocalGraph::part(2), LocalGraph::whole(3));
        for order in [[part, whole], [whole, part]] {
            let mut graph = LocalGraph::default()
                .lending(part, &[SHORT, whole])
                .lending(whole, &[LONG, part]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [false, false]);
        }
    }

    #[test]
    fn a_whole_that_turns_short_makes_the_part_it_lends_to_short() {
        let (part, whole, other) = (
            LocalGraph::part(2),
            LocalGraph::whole(3),
            LocalGraph::whole(4),
        );
        for order in [[part, whole, other], [other, part, whole]] {
            let mut graph = LocalGraph::default()
                .lending(part, &[whole])
                .lending(whole, &[LONG, other])
                .lending(other, &[SHORT, part]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [true; 3]);
        }
    }

    #[test]
    fn a_cycle_that_lends_only_short_borrows_is_short_whichever_is_asked_first() {
        let (part, whole) = (LocalGraph::part(2), LocalGraph::whole(3));
        for order in [[part, whole], [whole, part]] {
            let mut graph = LocalGraph::default()
                .lending(part, &[SHORT, whole])
                .lending(whole, &[part, part]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [true, true]);
        }
    }

    #[test]
    fn a_part_that_repeats_itself_is_short_once_the_whole_it_holds_is() {
        let (part, whole) = (LocalGraph::part(2), LocalGraph::whole(3));
        for order in [[part, whole], [whole, part]] {
            let mut graph = LocalGraph::default()
                .lending(part, &[whole, part])
                .lending(whole, &[SHORT, LONG, part]);
            assert_eq!(order.map(|borrow| graph.verdict(borrow)), [true, true]);
        }
    }
}
