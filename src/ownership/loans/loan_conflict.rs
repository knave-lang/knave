use super::access::Access;
use super::conflict_parts::{ConflictParts, NamedHolder};
use super::labeled_spans::LabeledSpans;
use super::later_use::LaterUse;
use super::lending::Lending;
use super::loan_conflict_problems::LoanConflictProblems;
use super::loan_holder::LoanHolder;
use super::place_access::PlaceAccess;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub struct LoanConflict<'b> {
    access: &'b PlaceAccess,
    lending: &'b Lending,
    conflicting: &'static dyn Access,
    holder: LoanHolder,
    later_use: Option<LaterUse>,
}

impl<'b> LoanConflict<'b> {
    pub fn found(
        access: &'b PlaceAccess,
        lending: &'b Lending,
        holder: LoanHolder,
    ) -> Option<Self> {
        Some(Self {
            access,
            lending,
            conflicting: lending.excluding(access)?,
            holder,
            later_use: None,
        })
    }

    pub fn used_later(self, later_use: Option<LaterUse>) -> Self {
        Self { later_use, ..self }
    }

    pub fn is_reported_in(&self, labeled: &LabeledSpans) -> bool {
        labeled.cover_any(&self.spans()) || self.captures_a_reported_value(labeled)
    }

    fn captures_a_reported_value(&self, labeled: &LabeledSpans) -> bool {
        self.conflicting.is_a_capture() && labeled.lie_within(self.access.span())
    }

    pub fn spans(&self) -> [Span; 2] {
        let mut spans = [self.access.span(), self.lending.lent().span()];
        spans.sort();
        spans
    }

    pub fn diagnostic(&self, bindings: &BindingArena) -> Diagnostic {
        let problems = LoanConflictProblems::new(self.parts(bindings));
        self.conflicting.conflict(&problems)
    }

    fn parts(&self, bindings: &BindingArena) -> ConflictParts {
        ConflictParts {
            place: self.access.place().named(bindings),
            lent_place: self.lending.lent().named(bindings),
            access_span: self.access.span(),
            lent_span: self.lending.lent().span(),
            holder: match self.holder {
                LoanHolder::Value(value) => {
                    NamedHolder::Value(bindings.get(value).name().to_string())
                }
                LoanHolder::Call if self.lending.lent().is_captured() => NamedHolder::ClosureInCall,
                LoanHolder::Call => NamedHolder::Call,
                LoanHolder::Result => NamedHolder::Result,
            },
            later_use: self.later_use,
        }
    }
}
