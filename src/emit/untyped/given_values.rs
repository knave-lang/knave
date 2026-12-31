use super::literal_context::LiteralContext;
use super::passed_values::PassedValues;
use super::typed_values::TypedValues;
use crate::emit::generic_positions::GivenArguments;
use crate::emit::type_anchor::{Certainty, TypeAnchor};

pub(in crate::emit) struct GivenValues<'s, 'a, V: ?Sized> {
    values: &'s V,
    anchor: &'s TypeAnchor<'a>,
    typed: &'s TypedValues<'a>,
}

impl<'s, 'a, V: PassedValues + ?Sized> GivenValues<'s, 'a, V> {
    pub(in crate::emit) fn new(
        values: &'s V,
        anchor: &'s TypeAnchor<'a>,
        typed: &'s TypedValues<'a>,
    ) -> Self {
        Self {
            values,
            anchor,
            typed,
        }
    }
}

impl<V: PassedValues + ?Sized> GivenArguments for GivenValues<'_, '_, V> {
    fn count(&self) -> usize {
        self.values.count()
    }

    fn read_a_context(&self, position: usize) -> bool {
        LiteralContext::is_read_by(self.values.value(position))
    }

    fn certainty(&self, position: usize) -> Certainty {
        self.anchor.certainty(self.values.value(position))
    }

    fn is_a_typed_function(&self, position: usize) -> bool {
        self.typed.include_the_function(self.values.value(position))
    }

    fn is_a_parameter(&self, position: usize) -> bool {
        self.typed
            .include_the_parameter(self.values.value(position))
    }
}
