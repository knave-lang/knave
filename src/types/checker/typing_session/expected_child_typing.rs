use super::TypingSession;
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::expectation::Expectation;
use crate::types::form_selection::FormSelection;
use crate::types::forms::{ExpectedChild, ExpectedChildTyping};
use crate::types::inferred_span::InferredSpan;
use crate::types::typed::TypedExpr;

impl ExpectedChildTyping for TypingSession<'_> {
    fn type_child_guided_by(
        &mut self,
        child: &Expr,
        expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        self.records.checking.inferred_expressions += 1;
        InferredSpan::around(self, child.span(), |session| {
            FormSelection::of_expected(child, expectation).type_in(session)
        })
    }

    fn type_child_against(
        &mut self,
        child: &Expr,
        expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        ExpectedChild::new(child, expectation).type_with(self)
    }
}
