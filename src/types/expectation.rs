use super::problems::MismatchContext;
use super::ty::Type;
use crate::source::Span;

pub(super) struct Expectation<'a> {
    pub(super) expected: &'a Type,
    pub(super) context: MismatchContext,
}

impl<'a> Expectation<'a> {
    pub(super) fn new(expected: &'a Type, context: MismatchContext) -> Self {
        Self { expected, context }
    }

    pub(super) fn plain(expected: &'a Type) -> Self {
        Self::new(expected, MismatchContext::Plain)
    }

    pub(super) fn of_definition(expected: &'a Type, signature: Option<Span>) -> Self {
        let context = signature.map_or(MismatchContext::Plain, |signature| {
            MismatchContext::Signature { signature }
        });
        Self::new(expected, context)
    }
}
