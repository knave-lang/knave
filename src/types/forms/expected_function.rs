use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct ExpectedFunction<'a> {
    pub parameters: &'a [Type],
    pub result: &'a Type,
    pub context: MismatchContext,
    pub written: bool,
    pub written_parts: WrittenExtent,
}

impl ExpectedFunction<'_> {
    pub(in crate::types) fn is_signed(&self) -> bool {
        self.written_parts == WrittenExtent::Whole
            && matches!(self.context, MismatchContext::Signature { .. })
    }
}
