use super::problems::MismatchContext;
use super::ty::Type;
use super::written_parameters::WrittenExtent;
use crate::source::Span;

pub(super) struct Expectation<'a> {
    pub(super) expected: &'a Type,
    pub(super) context: MismatchContext,
    written: WrittenExtent,
}

impl<'a> Expectation<'a> {
    pub(super) fn new(expected: &'a Type, context: MismatchContext) -> Self {
        Self {
            expected,
            context,
            written: WrittenExtent::Nowhere,
        }
    }

    pub(super) fn plain(expected: &'a Type) -> Self {
        Self::new(expected, MismatchContext::Plain)
    }

    pub(super) fn of_definition(expected: &'a Type, signature: Option<Span>) -> Self {
        let Some(signature) = signature else {
            return Self::plain(expected);
        };
        Self::new(expected, MismatchContext::Signature { signature }).written(WrittenExtent::Whole)
    }

    pub(super) fn written(self, written: WrittenExtent) -> Self {
        Self { written, ..self }
    }

    pub(super) fn without_context(&self) -> Self {
        Self::plain(self.expected).written(self.written)
    }

    pub(super) fn writes_function(&self) -> bool {
        self.written.writes_function(self.expected)
    }

    pub(super) fn written_parts(&self) -> WrittenExtent {
        self.written.of_parts(self.expected)
    }
}
