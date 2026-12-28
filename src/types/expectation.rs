use super::problems::MismatchContext;
use super::ty::Type;
use super::written_parameters::WrittenExtent;
use crate::core::TypeExpr;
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

    pub(super) fn of_definition(expected: &'a Type, signature: Option<&(TypeExpr, Span)>) -> Self {
        let Some((text, signature)) = signature else {
            return Self::plain(expected);
        };
        let context = MismatchContext::Signature {
            signature: *signature,
        };
        Self::new(expected, context).written(WrittenExtent::of_text(text))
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
