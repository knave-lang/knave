use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::checked_body::CheckedBody;
use super::labeled_spans::LabeledSpans;
use super::lent_place::LentPlace;
use super::loan_problems::LoanProblem;
use crate::ownership::problems::OwnershipProblems;

pub struct EscapingLoans<'b> {
    facts: &'b BodyFacts<'b>,
    body: &'b CheckedBody<'b>,
}

impl<'b> EscapingLoans<'b> {
    pub fn new(facts: &'b BodyFacts<'b>, body: &'b CheckedBody<'b>) -> Self {
        Self { facts, body }
    }

    pub fn problems(&self, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let owned = self.body.owned();
        let mut dropped_spans = FxHashSet::default();
        self.facts
            .origins()
            .returned_places()
            .into_iter()
            .filter_map(|lent| Some((lent, owned.of(lent.root())?)))
            .filter(|(lent, dropped)| !labeled.cover_any(&[lent.span(), dropped.span()]))
            .filter(|(lent, _)| !self.is_held_by_a_labeled_local(lent, labeled))
            .filter(|(_, dropped)| dropped_spans.insert(dropped.span()))
            .map(|(lent, dropped)| {
                let diagnostic = OwnershipProblems::local_borrow(lent.span(), &dropped);
                LoanProblem::escape_of(lent.root(), diagnostic)
            })
            .collect()
    }

    fn is_held_by_a_labeled_local(&self, lent: &LentPlace, labeled: &LabeledSpans) -> bool {
        (self.body.locals_holding(lent.span())).any(|local| labeled.labels(local))
    }
}
