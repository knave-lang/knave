use super::later_run::LaterRun;
use super::refutation::Refutation;
use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;
use crate::types::TypedProgram;

pub(super) struct HeldRefusal {
    error: Diagnostic,
    types: ValueTypes,
    is_certain: bool,
}

impl HeldRefusal {
    pub(super) fn new(error: Diagnostic, program: &TypedProgram) -> Self {
        let types = ValueTypes::at(error.primary().span(), program);
        let may_be_refuted = !types.hold_a_function()
            && Refutation::of(&error, program)
                .is_some_and(|refutation| refutation.may_come_after(program, &error));
        Self {
            is_certain: !may_be_refuted,
            types,
            error,
        }
    }

    pub(super) fn judged_again(self, later: &mut LaterRun<'_>) -> Option<Self> {
        if later.finds_again(&self.error) {
            return Some(Self::new(self.error, later.program()));
        }
        let is_gone = self.goes_away_in(later) || self.uses_up_a_new_error_of(later);
        (!is_gone).then_some(self)
    }

    fn goes_away_in(&self, later: &LaterRun<'_>) -> bool {
        later.finds_a_borrow_around(&self.error) || self.is_refuted_in(later.program())
    }

    fn is_refuted_in(&self, program: &TypedProgram) -> bool {
        !self.types.hold_a_function()
            && Refutation::of(&self.error, program).is_some_and(|refutation| {
                (refutation.concerns_the_lent_value() || self.learns_its_type_in(program))
                    && refutation.is_shown_by(program, &self.error)
            })
    }

    fn uses_up_a_new_error_of(&self, later: &mut LaterRun<'_>) -> bool {
        self.types.hold_a_function()
            && self.learns_its_type_in(later.program())
            && later.use_up_new_error_near(&self.error)
    }

    fn learns_its_type_in(&self, program: &TypedProgram) -> bool {
        let later = ValueTypes::at(self.error.primary().span(), program);
        later.are_known() && later != self.types
    }

    pub(super) fn reports(&self, error: &Diagnostic) -> bool {
        self.error.reports_the_error_of(error)
    }

    pub(super) fn is_repeated_by(&self, error: &Diagnostic) -> bool {
        self.reports(error) || self.has_the_causes_of(error)
    }

    fn has_the_causes_of(&self, error: &Diagnostic) -> bool {
        let causes = Self::causes_of(error);
        self.error.code() == error.code()
            && !causes.is_empty()
            && Self::causes_of(&self.error) == causes
    }

    fn causes_of(error: &Diagnostic) -> Vec<Span> {
        let primary = error.primary().span();
        (error.labels().map(Label::span))
            .filter(|label| *label != primary)
            .collect()
    }

    pub(super) fn is_certain(&self) -> bool {
        self.is_certain
    }

    pub(super) fn into_error(self) -> Diagnostic {
        self.error
    }
}
