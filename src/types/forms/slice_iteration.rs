use super::SliceIterationTyping;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct SliceIteration {
    span: Span,
}

impl SliceIteration {
    pub(in crate::types) fn new(span: Span) -> Self {
        Self { span }
    }

    pub(in crate::types) fn type_with<C: SliceIterationTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let element = context.fresh();
        let parameter = Type::shared(context.slice_of(element.clone()));
        let result = context.iterator_of(Type::shared(element));
        context.type_synthetic_call(SyntheticCall {
            signature: SyntheticSignature {
                template: SyntheticTemplate::ITERATE.text(),
                parameters: vec![parameter],
                result,
            },
            value,
            arguments: &[],
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::iteration_fixture::IterationFixture;
    use crate::types::ty::Type;

    #[test]
    fn a_slice_iteration_borrows_a_slice_of_a_fresh_element() {
        let mut fixture = IterationFixture::default();
        let _ = fixture.iterate_slice();
        assert_eq!(
            fixture.parameters(),
            Some(&IterationFixture::borrowed_slice())
        );
    }

    #[test]
    fn a_slice_iteration_yields_borrowed_elements() {
        let mut fixture = IterationFixture::default();
        let _ = fixture.iterate_slice();
        let expected = IterationFixture::iterator_of(Type::shared(CollectionFixtures::element()));
        assert_eq!(fixture.call().map(|call| &call.result), Some(&expected));
    }
}
