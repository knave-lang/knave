use super::access::Access;
use super::conflict_parts::{ConflictParts, NamedHolder};
use super::labeled_spans::LabeledSpans;
use super::later_use::LaterUse;
use super::lending::Lending;
use super::loan_conflict_problems::LoanConflictProblems;
use super::loan_holder::LoanHolder;
use super::loan_problems::LoanProblem;
use super::place_access::PlaceAccess;
use crate::core::BindingArena;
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
        labeled.cover_any(&self.spans()) || labeled.lie_within(self.access.span())
    }

    pub fn spans(&self) -> [Span; 2] {
        let mut spans = [self.access.span(), self.lending.lent().span()];
        spans.sort();
        spans
    }

    pub fn problem(&self, bindings: &BindingArena) -> LoanProblem {
        let wording = LoanConflictProblems::new(self.parts(bindings));
        let diagnostic = self.conflicting.conflict(&wording);
        if self.conflicting.depends_on_emitted_closure_kinds() {
            LoanProblem::until_kinds_are_emitted(diagnostic)
        } else {
            LoanProblem::conflict(diagnostic)
        }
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
                LoanHolder::Call if self.lending.lent().origin().is_captured() => {
                    NamedHolder::ClosureInCall
                }
                LoanHolder::Call => NamedHolder::Call,
                LoanHolder::Result => NamedHolder::Result,
            },
            later_use: self.later_use,
        }
    }
}
