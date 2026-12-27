use super::TypingSession;
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::forms::{ChildTyping, OperandTyping};
use crate::types::typed::TypedExpr;

impl OperandTyping for TypingSession<'_> {
    fn type_operand(&mut self, operand: &Expr, form: Span) -> Result<TypedExpr, Diagnostic> {
        let enclosing = self.collected.copies.calls.enter_type_text(Some(form));
        let typed = self.type_child(operand);
        self.collected.copies.calls.enter_type_text(enclosing);
        typed
    }
}
