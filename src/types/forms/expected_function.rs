use crate::types::expectation::ExpectedOrigin;
use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct ExpectedFunction<'a> {
    pub parameters: &'a [Type],
    pub result: &'a Type,
    pub context: MismatchContext,
    pub origin: ExpectedOrigin,
    pub extent_of_parts: WrittenExtent,
}

impl ExpectedFunction<'_> {
    pub(in crate::types) fn writes_parameters(&self) -> bool {
        matches!(
            self.origin,
            ExpectedOrigin::Signature | ExpectedOrigin::CalleeParameter
        )
    }

    pub(in crate::types) fn extent_of_parameters(&self) -> WrittenExtent {
        if self.is_signed() {
            self.extent_of_parts
        } else {
            WrittenExtent::Nowhere
        }
    }

    fn is_signed(&self) -> bool {
        self.origin == ExpectedOrigin::Signature
    }
}
