use crate::diagnostic::Diagnostic;
use crate::run::node::Node;
use crate::run::problems::UninterpretedForm;
use crate::source::Span;
use crate::types::TypedExpr;

pub trait ExpressionLinking {
    fn link(&mut self, expr: &TypedExpr) -> Result<Node, Diagnostic>;
    fn refused(&self, form: UninterpretedForm, span: Span) -> Diagnostic;
}
