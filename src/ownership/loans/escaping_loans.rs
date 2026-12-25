use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::labeled_spans::LabeledSpans;
use super::layer_marks::LayerMarks;
use super::recorded_loan::RecordedLoan;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::dropped_temporaries::DroppedTemporaries;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::problems::OwnershipProblems;
use crate::source::Span;

pub struct EscapingLoans<'b> {
    escaped: Vec<(LayerMarks, &'b RecordedLoan<'b>)>,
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
                .map(|(layer, loan)| (LayerMarks::from(layer), loan))
                .filter(|(marks, _)| marks.may_reach_the_caller())
                .collect(),
            owned,
            temporaries,
        }
    }

    pub fn lent_by(mut self, places: &FxHashSet<BindingId>) -> Self {
        self.escaped.retain(|(_, loan)| {
            (loan.of_place()).is_some_and(|loan| places.contains(&loan.lending().lent().root()))
        });
        self
    }

    pub fn of_places(&self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let mut dropped_spans = FxHashSet::default();
        self.dropped_places()
            .into_iter()
            .filter(|(lent, dropped)| !labeled.cover_any(&[*lent, dropped.span()]))
            .filter(|(_, dropped)| dropped_spans.insert(dropped.span()))
            .map(|(lent, dropped)| OwnershipProblems::local_borrow(lent, &dropped))
            .collect()
    }

    fn dropped_places(&self) -> Vec<(Span, DroppedValue)> {
        let (placed, unplaced): (Vec<_>, Vec<_>) = self
            .escaped
            .iter()
            .filter_map(|(marks, loan)| {
                let lent = loan.of_place()?.lending().lent();
                Some((*marks, (lent.span(), self.owned.of(lent.root())?)))
            })
            .partition(|(marks, _)| marks.place_the_loan());
        let dropped = if placed.is_empty() { unplaced } else { placed };
        dropped.into_iter().map(|(_, dropped)| dropped).collect()
    }

    pub fn of_temporaries(&self) -> Vec<DroppedValue> {
        self.escaped
            .iter()
            .filter(|(marks, _)| marks.return_a_temporary())
            .filter_map(|(_, loan)| match loan {
                RecordedLoan::Temporary(value) => self.temporaries.lent_to_a_call(value),
                RecordedLoan::Place(_) | RecordedLoan::Probe(_) => None,
            })
            .collect()
    }
}
