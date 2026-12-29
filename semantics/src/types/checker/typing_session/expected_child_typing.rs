use super::TypingSession;
use super::recovered_child::RecoveredChild;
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
            let typed = FormSelection::of_expected(child, expectation).type_in(session);
            typed.or_else(|problem| RecoveredChild::of_any_type(child).type_with(session, problem))
        })
    }

    fn type_child_against(
        &mut self,
        child: &Expr,
        expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        let recovered = RecoveredChild::expected(child, expectation.expected);
        let typed = ExpectedChild::new(child, expectation).type_with(self);
        typed.or_else(|problem| recovered.type_with(self, problem))
    }
}
