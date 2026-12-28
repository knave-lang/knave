use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, Diagnostics, Label};
use crate::source::Span;
use crate::types::{ProgramDefinitions, TypedProgram};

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

    pub(super) fn judged_again(self, found: &Diagnostics, program: &TypedProgram) -> Option<Self> {
        if self.is_among(found) {
            return Some(Self::new(self.error, program));
        }
        (!self.is_refuted_by(found, program)).then_some(self)
    }

    fn is_among(&self, found: &Diagnostics) -> bool {
        (found.in_source_order().into_iter()).any(|error| self.reports(error))
    }

    fn is_refuted_by(&self, found: &Diagnostics, program: &TypedProgram) -> bool {
        let later = ValueTypes::at(self.error.primary().span(), program);
        let learned = later.are_known() && later != self.types;
        learned && (!self.types.hold_a_function() || self.is_found_nearby(found, program))
    }

    fn is_found_nearby(&self, found: &Diagnostics, program: &TypedProgram) -> bool {
        let place = self.error.primary().span();
        let definitions = ProgramDefinitions::new(program).iter();
        let nearby: Vec<Span> = (definitions.map(|definition| definition.span))
            .filter(|definition| definition.contains(place))
            .collect();
        (found.in_source_order().into_iter())
            .filter(|error| error.code() == self.error.code())
            .any(|error| (nearby.iter()).any(|near| near.contains(error.primary().span())))
    }

    pub(super) fn reports(&self, error: &Diagnostic) -> bool {
        self.error.code() == error.code() && self.error.primary().span() == error.primary().span()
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
