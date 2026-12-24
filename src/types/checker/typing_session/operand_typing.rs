use std::rc::Rc;

use super::TypingSession;
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::forms::{ChildTyping, OperandTyping};
use crate::types::typed::TypedExpr;

impl OperandTyping for TypingSession<'_> {
    fn type_operand(&mut self, operand: &Expr) -> Result<TypedExpr, Diagnostic> {
        let copies = self.collected.copies.calls.replace_plan(Rc::default());
        let typed = self.type_child(operand);
        self.collected.copies.calls.replace_plan(copies);
        typed
    }
}
