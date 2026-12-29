use super::TypingSession;
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::form_selection::FormSelection;
use crate::types::forms::ChildTyping;
use crate::types::inferred_span::InferredSpan;
use crate::types::typed::TypedExpr;

impl ChildTyping for TypingSession<'_> {
    fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
        self.records.checking.inferred_expressions += 1;
        InferredSpan::around(self, child.span(), |session| {
            FormSelection::of(child).type_in(session)
        })
    }
}
