use crate::core::TypeExpr;
use crate::source::Span;
use crate::types::problems::MismatchContext;
use crate::types::signatures::WrittenExtent;
use crate::types::ty::Type;

mod expected_origin;
pub(in crate::types) use expected_origin::ExpectedOrigin;

pub(in crate::types) struct Expectation<'a> {
    pub(in crate::types) expected: &'a Type,
    pub(in crate::types) context: MismatchContext,
    pub(in crate::types) origin: ExpectedOrigin,
    pub(in crate::types) extent: WrittenExtent,
}

impl<'a> Expectation<'a> {
    pub(in crate::types) fn new(expected: &'a Type, context: MismatchContext) -> Self {
        Self {
            expected,
            context,
            origin: ExpectedOrigin::Surroundings,
            extent: WrittenExtent::Nowhere,
        }
    }

    pub(in crate::types) fn plain(expected: &'a Type) -> Self {
        Self::new(expected, MismatchContext::Plain)
    }

    pub(in crate::types) fn of_definition(
        expected: &'a Type,
        signature: Option<&(TypeExpr, Span)>,
    ) -> Self {
        let Some((text, signature)) = signature else {
            return Self::plain(expected);
        };
        Self {
            expected,
            context: MismatchContext::Signature {
                signature: *signature,
            },
            origin: ExpectedOrigin::Signature,
            extent: WrittenExtent::of_text(text),
        }
    }

    pub(in crate::types) fn with_extent(self, extent: WrittenExtent) -> Self {
        Self { extent, ..self }
    }

    pub(in crate::types) fn without_context(&self) -> Self {
        Self::plain(self.expected).with_extent(self.extent)
    }

    pub(in crate::types) fn writes_function(&self) -> bool {
        self.extent.writes_function(self.expected)
    }

    pub(in crate::types) fn extent_of_parts(&self) -> WrittenExtent {
        self.extent.of_parts(self.expected)
    }
}
