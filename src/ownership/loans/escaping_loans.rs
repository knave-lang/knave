use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::certainty::Certainty;
use super::labeled_spans::LabeledSpans;
use super::layer_marks::LayerMarks;
use super::recorded_loan::RecordedLoan;
use crate::diagnostic::Diagnostic;
use crate::ownership::dropped_temporaries::DroppedTemporaries;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::problems::OwnershipProblems;

pub struct EscapingLoans<'b> {
    escaped: Vec<(Certainty, &'b RecordedLoan<'b>)>,
    owned: OwnedValues<'b>,
    temporaries: DroppedTemporaries<'b>,
}

impl<'b> EscapingLoans<'b> {
    pub fn new(
        facts: &'b BodyFacts<'b>,
        owned: OwnedValues<'b>,
        temporaries: DroppedTemporaries<'b>,
    ) -> Self {
        Self {
            escaped: facts
                .origins()
                .escapes()
                .into_iter()
                .map(|(layer, loan)| (LayerMarks::from(layer).certainty, loan))
                .collect(),
            owned,
            temporaries,
        }
    }

    pub fn of_places(&self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let mut dropped_spans = FxHashSet::default();
        self.escaped
            .iter()
            .filter_map(|(_, loan)| loan.of_place())
            .map(|loan| loan.lending().lent())
            .filter_map(|lent| Some((lent, self.owned.of(lent.root())?)))
            .filter(|(lent, dropped)| !labeled.cover_any(&[lent.span(), dropped.span()]))
            .filter(|(_, dropped)| dropped_spans.insert(dropped.span()))
            .map(|(lent, dropped)| OwnershipProblems::local_borrow(lent.span(), &dropped))
            .collect()
    }

    pub fn of_temporaries(&self) -> Vec<DroppedValue> {
        self.escaped
            .iter()
            .filter(|(certainty, _)| *certainty == Certainty::Certain)
            .filter_map(|(_, loan)| match loan {
                RecordedLoan::Temporary(value) => self.temporaries.lent_to_a_call(value),
                RecordedLoan::Place(_) | RecordedLoan::Probe(_) => None,
            })
            .collect()
    }
}
