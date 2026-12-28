use crate::core::{TypeExpr, TypeExprKind};
use crate::source::Span;
use crate::types::typed::TypedLambda;

#[derive(Clone, Copy)]
pub(super) enum FunctionLabels<'f> {
    Written(&'f [TypeExpr], &'f TypeExpr),
    Inferred(&'f TypedLambda),
}

impl<'f> FunctionLabels<'f> {
    pub(super) fn parameter(&self, position: usize) -> Option<Span> {
        match self {
            Self::Written(parameters, _) => parameters.get(position).map(TypeExpr::span),
            Self::Inferred(lambda) => lambda.params.get(position).map(|param| param.span),
        }
    }

    pub(super) fn result(&self) -> Option<Span> {
        match self {
            Self::Written(_, result) => Some(result.span()),
            Self::Inferred(lambda) => lambda.body.expressions().last().map(|tail| tail.span),
        }
    }

    pub(super) fn written(signature: &'f TypeExpr) -> Option<Self> {
        match signature.kind() {
            TypeExprKind::Function(_, parameters, result) => {
                Some(Self::Written(parameters, result))
            }
            TypeExprKind::Where(_, function) => Self::written(function),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::FunctionLabels;
    use crate::core::{ClosureKind, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};

    struct SignatureFixture {
        source: SourceId,
    }

    impl SignatureFixture {
        const PARAMETER: Range<usize> = 5..6;
        const RESULT: Range<usize> = 8..9;

        fn new() -> Self {
            Self {
                source: SourceId::new(0),
            }
        }

        fn span(&self, range: Range<usize>) -> Span {
            Span::new(self.source, range)
        }

        fn hole(&self, range: Range<usize>) -> TypeExpr {
            TypeExpr::new(TypeExprKind::Hole, self.span(range))
        }

        fn function(&self) -> TypeExpr {
            let parameters = vec![self.hole(Self::PARAMETER)];
            let result = Box::new(self.hole(Self::RESULT));
            TypeExpr::new(
                TypeExprKind::Function(ClosureKind::Fn, parameters, result),
                self.span(0..10),
            )
        }
    }

    #[test]
    fn a_where_signature_labels_the_parts_of_its_function() {
        let fixture = SignatureFixture::new();
        let bounded = TypeExpr::new(
            TypeExprKind::Where(Vec::new(), Box::new(fixture.function())),
            fixture.span(0..20),
        );
        let labels = FunctionLabels::written(&bounded).expect("a where wraps a function type");
        assert_eq!(
            labels.parameter(0),
            Some(fixture.span(SignatureFixture::PARAMETER))
        );
        assert_eq!(labels.parameter(1), None);
        assert_eq!(
            labels.result(),
            Some(fixture.span(SignatureFixture::RESULT))
        );
    }

    #[test]
    fn a_signature_that_is_not_a_function_labels_nothing() {
        let fixture = SignatureFixture::new();
        assert!(FunctionLabels::written(&fixture.hole(0..1)).is_none());
    }
}
