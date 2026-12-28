use super::later_run::LaterRun;
use super::left_scopes::LeftScopes;
use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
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
        Self {
            is_certain: types.hold_a_function() || !types.are_learned_after(program),
            types,
            error,
        }
    }

    pub(super) fn judged_again(self, later: &mut LaterRun<'_>) -> Option<Self> {
        if later.finds_again(&self.error) {
            return Some(Self::new(self.error, later.program()));
        }
        if !self.learns_its_type_in(later.program()) {
            return Some(self);
        }
        let stands = if self.types.hold_a_function() {
            later.take_new_error_near(&self.error).is_none()
        } else {
            self.still_lets_a_borrow_out_in(later.program())
        };
        stands.then_some(self)
    }

    fn learns_its_type_in(&self, program: &TypedProgram) -> bool {
        let later = ValueTypes::at(self.error.primary().span(), program);
        later.are_known() && later != self.types
    }

    fn still_lets_a_borrow_out_in(&self, program: &TypedProgram) -> bool {
        let code = self.error.code();
        if code == Some(&DiagnosticCode::LOCAL_BORROW) {
            return LeftScopes::of(&self.error, program)
                .values()
                .may_hold_a_borrow(program);
        }
        code == Some(&DiagnosticCode::LENT_LOCAL_BORROW)
            && ValueTypes::at(self.error.primary().span(), program).may_hold_a_borrow(program)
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
