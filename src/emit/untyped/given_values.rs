use super::literal_context::LiteralContext;
use super::passed_values::PassedValues;
use super::typed_functions::TypedFunctions;
use crate::emit::generic_positions::GivenArguments;
use crate::emit::type_anchor::{Certainty, TypeAnchor};

pub(in crate::emit) struct GivenValues<'s, 'a, V: ?Sized> {
    values: &'s V,
    anchor: &'s TypeAnchor<'a>,
    functions: &'s TypedFunctions<'a>,
}

impl<'s, 'a, V: PassedValues + ?Sized> GivenValues<'s, 'a, V> {
    pub(in crate::emit) fn new(
        values: &'s V,
        anchor: &'s TypeAnchor<'a>,
        functions: &'s TypedFunctions<'a>,
    ) -> Self {
        Self {
            values,
            anchor,
            functions,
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

    fn is_typed(&self, position: usize) -> bool {
        self.functions.include(self.values.value(position))
    }
}
