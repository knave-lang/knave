use super::problems::MismatchContext;
use super::ty::Type;
use super::written_parameters::WrittenExtent;
use crate::core::TypeExpr;
use crate::source::Span;

mod expected_origin;
mod shared_layers;
pub(super) use expected_origin::ExpectedOrigin;
pub(super) use shared_layers::SharedLayers;

pub(super) struct Expectation<'a> {
    pub(super) expected: &'a Type,
    pub(super) context: MismatchContext,
    pub(super) origin: ExpectedOrigin,
    pub(super) extent: WrittenExtent,
}

impl<'a> Expectation<'a> {
    pub(super) fn new(expected: &'a Type, context: MismatchContext) -> Self {
        Self {
            expected,
            context,
            origin: ExpectedOrigin::Surroundings,
            extent: WrittenExtent::Nowhere,
        }
    }

    pub(super) fn plain(expected: &'a Type) -> Self {
        Self::new(expected, MismatchContext::Plain)
    }

    pub(super) fn of_definition(expected: &'a Type, signature: Option<&(TypeExpr, Span)>) -> Self {
        let Some((text, signature)) = signature else {
            return Self::of_an_earlier_round(expected);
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

    fn of_an_earlier_round(expected: &'a Type) -> Self {
        Self {
            origin: ExpectedOrigin::EarlierRound,
            ..Self::plain(expected)
        }
    }

    pub(super) fn with_extent(self, extent: WrittenExtent) -> Self {
        Self { extent, ..self }
    }

    pub(super) fn without_context(&self) -> Self {
        Self::plain(self.expected).with_extent(self.extent)
    }

    pub(super) fn writes_function(&self) -> bool {
        self.extent.writes_function(self.expected)
    }

    pub(super) fn extent_of_parts(&self) -> WrittenExtent {
        self.extent.of_parts(self.expected)
    }
}
