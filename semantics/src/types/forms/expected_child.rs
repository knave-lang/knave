use super::{ExpectedBorrows, ExpectedChildTyping, FunctionCopying, TypeFitting};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::expectation::Expectation;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct ExpectedChild<'e> {
    child: &'e Expr,
    expectation: Expectation<'e>,
}

impl<'e> ExpectedChild<'e> {
    pub(in crate::types) fn new(child: &'e Expr, expectation: Expectation<'e>) -> Self {
        Self { child, expectation }
    }

    pub(in crate::types) fn type_with<C>(self, context: &mut C) -> Result<TypedExpr, Diagnostic>
    where
        C: ExpectedChildTyping + ExpectedBorrows + TypeFitting + FunctionCopying,
    {
        let value = context.type_child_guided_by(self.child, &self.expectation)?;
        let value = if self.expectation.writes_function() {
            context.copy_bound_function(value)
        } else if self.expectation.origin.is_an_earlier_round() {
            context.fit_result_of_an_earlier_round(value, self.expectation.expected)
        } else {
            context.fit_borrow(value, self.expectation.expected)
        };
        context.fit(self.expectation, &value.ty, value.span)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::ExpectedChild;
    use crate::core::{Expr, Literal};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::expectation::Expectation;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{ExpectedBorrows, ExpectedChildTyping, FunctionCopying, TypeFitting};
    use crate::types::problems::{MismatchContext, TypeProblems};
    use crate::types::ty::Type;
    use crate::types::typed::TypedExpr;

    #[derive(Default)]
    struct ExpectedChildFixture {
        refuses_the_fit: bool,
        guiding_types: Vec<Type>,
        fitted: Vec<Type>,
        fits_against_a_signature: bool,
    }

    impl ExpectedChildFixture {
        fn refusing_the_fit() -> Self {
            Self {
                refuses_the_fit: true,
                ..Self::default()
            }
        }

        fn type_child(&mut self) -> Result<TypedExpr, Diagnostic> {
            let child = FormFixtures::leaf(Literal::Bool(true));
            let context = MismatchContext::Signature {
                signature: FormFixtures::span(),
            };
            ExpectedChild::new(&child, Expectation::new(&Type::bool(), context)).type_with(self)
        }
    }

    impl ExpectedChildTyping for ExpectedChildFixture {
        fn type_child_guided_by(
            &mut self,
            _child: &Expr,
            expectation: &Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            self.guiding_types.push(expectation.expected.clone());
            Ok(FormFixtures::typed_leaf(
                Literal::Bool(true),
                Type::shared(Type::bool()),
            ))
        }

        fn type_child_against(
            &mut self,
            _child: &Expr,
            _expectation: Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            unreachable!("an expected child fits itself")
        }
    }

    impl FunctionCopying for ExpectedChildFixture {
        fn copy_bound_function(&self, value: TypedExpr) -> TypedExpr {
            value
        }

        fn binds_function(&self, _value: &TypedExpr) -> bool {
            false
        }
    }

    impl ExpectedBorrows for ExpectedChildFixture {
        fn fit_borrow(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr {
            TypedExpr {
                ty: expected.clone(),
                ..value
            }
        }

        fn fit_result_of_an_earlier_round(
            &mut self,
            _value: TypedExpr,
            _expected: &Type,
        ) -> TypedExpr {
            unreachable!("a signature is no earlier round")
        }
    }

    impl TypeFitting for ExpectedChildFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            found: &Type,
            span: Span,
        ) -> Result<(), Diagnostic> {
            self.fitted.push(found.clone());
            self.fits_against_a_signature =
                matches!(expectation.context, MismatchContext::Signature { .. });
            if self.refuses_the_fit {
                return Err(TypeProblems::quote_at_runtime(span));
            }
            Ok(())
        }
    }

    #[test]
    fn an_expected_child_is_guided_by_its_expected_type() {
        let mut fixture = ExpectedChildFixture::default();

        fixture.type_child().expect("the child fits");

        assert_eq!(fixture.guiding_types, [Type::bool()]);
    }

    #[test]
    fn an_expected_child_fits_its_borrow_before_its_type() {
        let mut fixture = ExpectedChildFixture::default();

        let child = fixture.type_child().expect("the child fits");

        assert_eq!(fixture.fitted, [Type::bool()]);
        assert_eq!(child.ty, Type::bool());
    }

    #[test]
    fn an_expected_child_fits_in_the_context_of_its_expectation() {
        let mut fixture = ExpectedChildFixture::default();

        fixture.type_child().expect("the child fits");

        assert!(fixture.fits_against_a_signature);
    }

    #[test]
    fn a_refused_fit_refuses_the_child() {
        assert!(
            ExpectedChildFixture::refusing_the_fit()
                .type_child()
                .is_err()
        );
    }
}
